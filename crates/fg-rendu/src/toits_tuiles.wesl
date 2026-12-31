// Façades et toits, avec des matières **fabriquées par le jeu** (`fg_zone::matieres`) : brique, pierre, enduit et béton sur
// les murs, tuiles et ardoises sur les pans ; bois et bac acier sont calculés ici. Chaque bâtiment porte sa fiche dans la
// seconde coordonnée de texture (`fg_zone::fiche`) : travées du mur, étages, style, couverture. Le style décide des
// fenêtres (petits carreaux, encadrements de pierre, volets roulants, vitrine, lancettes), des chaînes d'angle, du
// bandeau, du soubassement, des portails. Les fenêtres sont en creux (parallaxe analytique) et, de près, on voit la pièce
// derrière la vitre (intérieur simulé, sans aucune géométrie). Au loin, tout se fond dans la teinte moyenne : rien ne
// scintille. Dimensions et couleurs : valeurs d'habillage, NON VÉRIFIÉES.
import fg_rendu::eclairage_mat::eclairer_mat;
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{main_pass_post_lighting_processing};
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT;
import bevy_pbr::render::mesh_view_bindings::{view, lights};

struct Tiles {
    // x : force du relief des matières, y : distance (m) où il commence à s'effacer, z : distance où il a disparu,
    // w : 1 si les fenêtres sont dessinées.
    tune: vec4<f32>,
    // xy : origine de rendu en repère local (m, est puis nord), ramenée modulo 8192.
    origin: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> tiles: Tiles;
// Couches : 0 enduit, 1 brique, 2 pierre de taille, 3 béton, 4 tuile, 5 ardoise, 6 moellons. `relief` : normale en RVB.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var matieres_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var matieres_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var reliefs_tex: texture_2d_array<f32>;

// Largeur au sol (m) d'une tuile de chaque matière (`Genre::cote_m`).
const COTES = array<f32, 7>(2.0, 1.2, 1.6, 2.4, 1.36, 1.32, 2.0);
// Les matières à teinter sont claires mais pas blanches : ce gain les ramène à la teinte choisie.
const GAINS = array<f32, 7>(1.25, 1.0, 1.0, 1.35, 1.4, 1.4, 1.05);

// Une travée de façade (m) et le retrait de la menuiserie dans le mur.
const TRAVEE = vec2<f32>(3.5, 3.0);
const CREUX = 0.14;

fn hash12(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// Bruit de valeur lisse.
fn bruit(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash12(i), hash12(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash12(i + vec2<f32>(0.0, 1.0)), hash12(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

// Part d'un pixel de taille `fw` centré en `p` couverte par le rectangle : bords lisses à toute distance.
fn couvre(p: vec2<f32>, bas: vec2<f32>, haut: vec2<f32>, fw: vec2<f32>) -> f32 {
    let l = max(fw, vec2<f32>(1.0e-4));
    let c = clamp((min(p + 0.5 * l, haut) - max(p - 0.5 * l, bas)) / l, vec2<f32>(0.0), vec2<f32>(1.0));
    return c.x * c.y;
}

// Visibilité d'un motif de période `periode` quand un pixel couvre `fw` : 0 quand il scintillerait.
fn net(periode: f32, fw: f32) -> f32 {
    return 1.0 - smoothstep(periode * 0.22, periode * 0.6, fw);
}

// La pièce derrière une vitre : on suit le regard (`r`, vers l'intérieur) depuis le point `o` de la fenêtre jusqu'au mur
// du fond, au sol, au plafond ou aux côtés d'une boîte de la taille de la travée.
fn piece(o: vec2<f32>, r: vec3<f32>, graine: f32) -> vec3<f32> {
    let fond = 3.2;
    var t = fond / max(r.z, 0.05);
    var face = 0u;
    if abs(r.x) > 1.0e-4 {
        let tx = (select(0.0, TRAVEE.x, r.x > 0.0) - o.x) / r.x;
        if tx < t {
            t = tx;
            face = 1u;
        }
    }
    if abs(r.y) > 1.0e-4 {
        let ty = (select(0.0, TRAVEE.y, r.y > 0.0) - o.y) / r.y;
        if ty < t {
            t = ty;
            face = select(3u, 2u, r.y > 0.0);
        }
    }
    let h = vec3<f32>(o + r.xy * t, r.z * t);
    var peintures = array<vec3<f32>, 4>(
        vec3<f32>(0.55, 0.50, 0.40), vec3<f32>(0.45, 0.47, 0.50), vec3<f32>(0.50, 0.36, 0.26), vec3<f32>(0.62, 0.61, 0.57),
    );
    let peinture = peintures[u32(graine * 53.0) % 4u];
    var c = peinture;
    if face == 2u {
        c = vec3<f32>(0.70, 0.69, 0.66);
    } else if face == 3u {
        c = vec3<f32>(0.20, 0.11, 0.05) * (0.85 + 0.3 * step(0.5, fract(h.x * 5.0)));
    } else if face == 1u {
        c = peinture * 0.75;
    } else {
        // Au fond : un meuble bas, un meuble haut, un cadre au mur.
        let meuble = couvre(h.xy, vec2<f32>(0.4 + graine, 0.0), vec2<f32>(1.7 + graine, 0.85), vec2<f32>(0.02));
        let haut = couvre(h.xy, vec2<f32>(2.45, 0.0), vec2<f32>(3.05, 1.9), vec2<f32>(0.02));
        let cadre = couvre(h.xy, vec2<f32>(0.9 + graine, 1.35), vec2<f32>(1.5 + graine, 1.85), vec2<f32>(0.02));
        c = mix(c, vec3<f32>(0.13, 0.07, 0.035), max(meuble, haut));
        c = mix(c, vec3<f32>(0.12, 0.20, 0.26) + 0.3 * hash12(vec2<f32>(graine, 3.0)), cadre);
    }
    // La pièce s'assombrit en s'éloignant de la fenêtre.
    return c * 0.20 * exp(-h.z * 0.45);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let world = in.world_position.xyz;
    let dist = distance(world, view.world_position);
    let teinte = pbr_input.material.base_color.rgb;
    // La matière du mur est portée par l'alpha de la couleur de sommet (voir `bati_view.rs`).
    let code = i32(round((1.0 - pbr_input.material.base_color.a) * 8.0));
    pbr_input.material.base_color.a = 1.0;
    // La fiche : travées du mur, puis étages + 16 × style + 128 × couverture + 512 × graine.
    var fiche = vec2<f32>(0.0);
    @if(VERTEX_UVS_B)
    {
        fiche = in.uv_b;
    }
    let travees = round(fiche.x);
    let paquet = u32(round(fiche.y));
    let etages = f32(paquet & 15u);
    let style = (paquet >> 4u) & 7u;
    let couverture = (paquet >> 7u) & 3u;
    let n = normalize(pbr_input.N);
    let fade = 1.0 - smoothstep(tiles.tune.y, tiles.tune.z, dist);
    // Pan incliné : pente (cosinus de l'inclinaison) entre 0,5 et 0,96 ; murs (≈ 0) et toits plats (≈ 1) exclus.
    let pitched = smoothstep(0.50, 0.60, n.y) * (1.0 - smoothstep(0.955, 0.985, n.y));
    let mur = 1.0 - smoothstep(0.25, 0.45, abs(n.y));
    let p_all = vec2<f32>(world.x + tiles.origin.x, -world.z + tiles.origin.y);
    let hn = normalize(vec2<f32>(n.x, -n.z) + vec2<f32>(1.0e-6, 0.0));
    // T : le long du mur (ou en travers du pan) ; c'est aussi le sens croissant des travées.
    let t3 = vec3<f32>(-hn.y, 0.0, -hn.x);
    let descente = dot(p_all, hn) / max(n.y, 0.3);
    let travers = dot(p_all, vec2<f32>(-hn.y, hn.x));
    let toit = n.y > 0.5;
    let ardoise = couverture == 1u || (paquet == 0u && teinte.b > teinte.r);
    // Deux fermes ou maisons anciennes en pierre sur trois sont en moellons : la taille reste aux angles et aux baies.
    let rustique = !toit && code == 2 && (style == 0u || style == 6u) && hash12(vec2<f32>(f32(paquet >> 9u), 31.0)) < 0.65;
    let couche = select(select(clamp(code, 0, 3), select(4, 5, ardoise), toit), 6, rustique);
    let cote = COTES[couche];
    // Mur : (horizontale, −altitude) ; pan : (travers, descente). Dérivées prises en flot uniforme.
    let uv = select(vec2<f32>(travers, -world.y), vec2<f32>(travers, descente), toit) / cote;
    let gx = dpdx(uv);
    let gy = dpdy(uv);
    var c = textureSampleGrad(matieres_tex, matieres_smp, uv, couche, gx, gy).rgb;
    // La carte ne garde que x et y (BC5) ; z s'en déduit.
    var rxy = textureSampleGrad(reliefs_tex, matieres_smp, uv, couche, gx, gy).xy * 2.0 - 1.0;
    let pixel_m = max(length(dpdx(world)), length(dpdy(world)));
    // Position sur la façade (m) : travées en `u`, étages en `v` (le rez-de-chaussée commence à v = 1).
    let facade = in.uv * TRAVEE;
    let fw = fwidth(facade);
    let sur_facade = mur > 0.5 && any(abs(in.uv - vec2<f32>(0.04)) > vec2<f32>(1.0e-3));
    // Hauteur au-dessus du sol visible, et place le long du mur (m).
    let hauteur = facade.y - TRAVEE.y;
    let long = travees * TRAVEE.x;
    let egout = etages * TRAVEE.y;
    // Graine du bâtiment : la sienne (la couleur, assombrie au pied des murs, changerait avec la hauteur).
    let bati = select(hash12(floor(teinte.rg * 251.0) + floor(teinte.b * 97.0)), hash12(vec2<f32>(f32(paquet >> 9u), 7.0)), paquet > 0u);

    var gain = GAINS[couche];
    var rugosite = select(0.92, 0.55, couche == 5);
    // Bois (4) et bac acier (5) des murs, bac acier et fibrociment des toits : calculés.
    if !toit && code == 4 {
        let planche = travers / 0.17;
        let joint = smoothstep(0.0, 0.10, min(fract(planche), 1.0 - fract(planche)));
        let v = net(0.17, pixel_m);
        let veine = bruit(vec2<f32>(planche * 9.0, world.y * 1.3 + floor(planche) * 7.0));
        c = vec3<f32>(mix(0.92, mix(0.30, 1.0, joint) * (0.72 + 0.4 * hash12(vec2<f32>(floor(planche), 5.0)) + 0.2 * veine), v));
        rxy = vec2<f32>(0.0);
        gain = 1.0;
        rugosite = 0.85;
    } else if (!toit && code == 5) || (toit && couverture == 2u) {
        let onde = travers / select(0.26, 0.33, toit) * 6.2831853;
        let v = net(0.3, pixel_m);
        c = vec3<f32>(1.0 + 0.10 * cos(onde) * v);
        // La rouille remonte du pied et coule des fixations.
        let rouille = smoothstep(0.62, 0.82, bruit(vec2<f32>(travers * 1.7, world.y * 0.35)) * 0.6 + 0.4 * bruit(p_all * 0.23));
        c *= mix(vec3<f32>(1.0), vec3<f32>(1.25, 0.72, 0.48), rouille * 0.6);
        rxy = vec2<f32>(sin(onde) * 0.55 * v, 0.0);
        gain = 1.0;
        rugosite = 0.42;
    }
    let r = vec3<f32>(rxy, sqrt(max(1.0 - dot(rxy, rxy), 0.0)));

    var flat = false;
    if mur > 0.5 || pitched > 0.0 {
        let haut3 = select(
            vec3<f32>(0.0, 1.0, 0.0),
            -normalize(vec3<f32>(n.x, -(n.x * n.x + n.z * n.z) / max(n.y, 0.3) - 1.0e-4, n.z)),
            toit,
        );
        let k_relief = tiles.tune.x * fade;
        let n_mat = normalize(t3 * r.x * k_relief + haut3 * r.y * k_relief + n * r.z);
        var albedo = teinte * c * gain;
        // Mousses et lichens sur les couvertures anciennes.
        if toit && (style == 0u || style == 1u || style == 5u) && couverture != 2u {
            let tache = bruit(p_all * 0.55) * 0.65 + 0.35 * bruit(p_all * 2.7);
            let mousse = smoothstep(0.60, 0.78, tache) * (0.25 + 0.5 * bati);
            albedo = mix(albedo, vec3<f32>(0.085, 0.095, 0.040) * (0.7 + 0.6 * bruit(p_all * 6.0)), mousse * fade);
            let pale = smoothstep(0.80, 0.90, bruit(p_all * 6.0 + 40.0)) * net(0.16, pixel_m);
            albedo = mix(albedo, vec3<f32>(0.24, 0.23, 0.15), pale * 0.3);
        }
        pbr_input.N = n_mat;
        pbr_input.material.base_color = vec4<f32>(albedo, 1.0);
        pbr_input.material.perceptual_roughness = rugosite;
    } else {
        flat = true;
    }

    // ------------------------------------------------------------------------------------------------------ façade
    if tiles.tune.w > 0.5 && sur_facade && travees > 0.0 {
        var col = pbr_input.material.base_color.rgb;
        var norm = pbr_input.N;
        var rug = pbr_input.material.perceptual_roughness;
        var refl = pbr_input.material.reflectance;
        var lueur = vec3<f32>(0.0);
        // Les baies sont filtrées par leur surface couverte : elles restent lisibles tant qu'un pixel est plus petit qu'elles.
        let loin = smoothstep(0.30, 1.00, max(fw.x, fw.y));
        let soleil = select(vec3<f32>(0.0, 1.0, 0.0), lights.directional_lights[0].direction_to_light, lights.n_directional_lights > 0u);
        let st = vec3<f32>(dot(soleil, t3), soleil.y, dot(soleil, n));
        // Déplacement sur la façade, par mètre de profondeur, d'un rayon qui remonte vers le soleil.
        let vers_soleil = st.xy / max(st.z, 0.12);
        let eclaire = st.z > 0.0 && soleil.y > 0.0;
        let v = normalize(view.world_position - world);
        let vt = vec3<f32>(dot(v, t3), v.y, dot(v, n));
        let glisse = -vt.xy / max(vt.z, 0.18);

        // Une seule des quatre orientations d'un bâtiment porte le portail ou la porte de garage.
        let cote_porte = hash12(floor(hn * 2.5 + 0.13) + bati * 97.0);
        let taille = vec2<f32>(long, egout);
        let q = vec2<f32>(facade.x, hauteur);
        let pierre_taille = vec3<f32>(0.66, 0.58, 0.42);
        let ancien = style == 0u || style == 1u || style == 5u;

        // Pierre de taille : chaînes d'angle aux coins, blocs longs et courts alternés.
        var chaine = 0.0;
        if ancien && code >= 0 && code <= 2 && (code == 2 || code == 1 || bati > 0.5) {
            let assise = floor(hauteur / 0.32);
            let largeur = select(0.30, 0.52, (u32(assise + 64.0) & 1u) == 0u);
            let coin = min(facade.x, long - facade.x);
            chaine = 1.0 - smoothstep(largeur - fw.x, largeur + fw.x, coin);
            let joint = 1.0 - net(0.32, fw.y) * (1.0 - smoothstep(0.0, 0.07, min(fract(hauteur / 0.32), 1.0 - fract(hauteur / 0.32))));
            let bloc = 0.86 + 0.26 * hash12(vec2<f32>(assise, floor(hn.x * 3.0) + bati * 11.0));
            col = mix(col, pierre_taille * bloc * mix(0.78, 1.0, joint), chaine);
            norm = normalize(mix(norm, n, chaine * 0.7));
        }

        // Château découvert : contreforts plats toutes les deux travées.
        let fort = style == 5u && couverture == 3u;
        if fort && travees >= 3.0 {
            let x = abs(fract(facade.x / (2.0 * TRAVEE.x) + 0.5) - 0.5) * 2.0 * TRAVEE.x;
            let pile = 1.0 - smoothstep(0.75 - fw.x, 0.75 + fw.x, x);
            let ombre_pile = (1.0 - smoothstep(0.75, 1.15, x)) * (1.0 - pile);
            col = mix(col, col * 1.10, pile);
            col *= 1.0 - 0.30 * ombre_pile * fade;
        }

        // Soubassement : pierre sombre ou enduit taloché, humidité qui monte.
        if code <= 3 {
            let socle = 1.0 - smoothstep(0.42 - fw.y, 0.42 + fw.y, hauteur);
            let grain = 0.85 + 0.3 * bruit(vec2<f32>(travers * 3.0, world.y * 4.0));
            col = mix(col, select(col * 0.55, vec3<f32>(0.23, 0.21, 0.18) * grain, ancien), socle);
            let remontee = (1.0 - smoothstep(0.3, 1.3, hauteur + 0.5 * bruit(vec2<f32>(travers * 1.4, 1.0)))) * (0.10 + 0.22 * bati);
            col *= 1.0 - remontee;
        }
        // Coulures sous le toit.
        let coulure = smoothstep(0.55, 0.85, bruit(vec2<f32>(travers * 3.3, world.y * 0.22)));
        col *= 1.0 - 0.16 * coulure * smoothstep(egout - 2.2, egout, hauteur) * fade;

        // Bandeaux de pierre : à chaque étage sur les façades de la reconstruction, corniche sur l'ancien.
        if ancien && etages >= 1.0 {
            var bande = couvre(q, vec2<f32>(-9.0, egout - 0.20), vec2<f32>(1.0e4, egout), fw);
            if style == 1u && etages >= 2.0 {
                bande = max(bande, couvre(q, vec2<f32>(-9.0, TRAVEE.y - 0.07), vec2<f32>(1.0e4, TRAVEE.y + 0.09), fw));
            }
            col = mix(col, pierre_taille * 1.05, bande);
        }

        var dessine = false;
        // Part du mur occupée par les baies (elle assombrit la moyenne vue de loin).
        var part = 0.0;
        // --------------------------------------------------------------------------------------- portails et garages
        if style == 3u && travees >= 2.0 && cote_porte < 0.45 {
            let demi = min(2.3, 0.4 * long);
            let haut = min(4.3, max(egout - 0.35, 2.4));
            let porte = couvre(q, vec2<f32>(0.5 * long - demi, -1.0), vec2<f32>(0.5 * long + demi, haut), fw);
            let rail = couvre(q, vec2<f32>(0.5 * long - 1.9 * demi, haut), vec2<f32>(0.5 * long + 1.9 * demi, haut + 0.14), fw);
            let lame = mix(0.5, smoothstep(0.0, 0.25, abs(fract(q.x / 0.55) - 0.5) * 2.0), net(0.55, fw.x));
            let fente = 1.0 - couvre(q, vec2<f32>(0.5 * long - 0.025, -1.0), vec2<f32>(0.5 * long + 0.025, haut), fw);
            col = mix(col, teinte * (0.50 + 0.25 * lame) * mix(0.25, 1.0, fente), porte);
            col = mix(col, vec3<f32>(0.09, 0.09, 0.09), rail);
            norm = normalize(mix(norm, n, porte));
            rug = mix(rug, 0.45, porte);
        }
        // Hauts jours des grands bâtiments maçonnés (ateliers, gymnases, écoles) : sans eux, des murs nus.
        if style == 3u && code != 5 && egout >= 3.5 && !dessine {
            let baie = vec2<f32>(fract(q.x / 3.5) * 3.5, q.y);
            let vitre = couvre(baie, vec2<f32>(0.9, egout - 1.7), vec2<f32>(2.6, egout - 0.7), fw)
                * couvre(q, vec2<f32>(0.6, 0.0), vec2<f32>(long - 0.6, egout), fw);
            // De loin, la moyenne du bandeau.
            let trame = mix(0.45 * couvre(q, vec2<f32>(0.6, egout - 1.7), vec2<f32>(long - 0.6, egout - 0.7), fw), vitre, net(3.5, fw.x));
            col = mix(col, vec3<f32>(0.07, 0.09, 0.11), trame);
            part = 0.49 / egout;
            norm = normalize(mix(norm, n, trame));
            rug = mix(rug, 0.15, trame);
        }
        // Bande translucide en haut des hangars.
        if style == 3u && code == 5 && etages >= 2.0 {
            let clair = couvre(q, vec2<f32>(0.6, egout - 1.25), vec2<f32>(long - 0.6, egout - 0.45), fw)
                * mix(1.0, step(0.25, fract(q.x / 2.0)), net(2.0, fw.x));
            col = mix(col, vec3<f32>(0.34, 0.40, 0.40), clair);
            rug = mix(rug, 0.2, clair);
        }
        let travee_n = floor(in.uv.x);
        let etage_n = floor(in.uv.y);
        let garage = (style == 6u && cote_porte < 0.5 && travee_n == floor(0.5 * (travees - 1.0)))
            || (style == 2u && etage_n == 1.0 && travees >= 2.0 && travee_n == travees - 1.0 && cote_porte < 0.4);
        if garage && in.uv.y >= 1.0 && etage_n == 1.0 {
            let p = vec2<f32>(fract(in.uv.x), fract(in.uv.y)) * TRAVEE;
            let demi = 1.2;
            let porte = couvre(p, vec2<f32>(1.75 - demi, -1.0), vec2<f32>(1.75 + demi, min(2.15, max(egout - 0.1, 1.7))), fw);
            let tableau = couvre(p, vec2<f32>(1.75 - demi - 0.1, -1.0), vec2<f32>(1.75 + demi + 0.1, 2.27), fw);
            col = mix(col, col * 0.6, tableau);
            var portails = array<vec3<f32>, 4>(
                vec3<f32>(0.66, 0.65, 0.62), vec3<f32>(0.05, 0.055, 0.065), vec3<f32>(0.17, 0.09, 0.04), vec3<f32>(0.06, 0.12, 0.10),
            );
            let rainure = mix(0.93, smoothstep(0.0, 0.12, fract(p.y / 0.42)) * 0.3 + 0.7, net(0.42, fw.y));
            col = mix(col, portails[u32(bati * 29.0) % 4u] * rainure, porte);
            norm = normalize(mix(norm, n, max(porte, tableau)));
            rug = mix(rug, 0.4, porte);
            dessine = true;
        }

        // ----------------------------------------------------------------------------------------------- les baies
        let habitable = in.uv.y >= 1.0 && style != 3u && style != 6u && !dessine;
        if habitable {
            var p = vec2<f32>(fract(in.uv.x), fract(in.uv.y)) * TRAVEE;
            let baie = hash12(floor(in.uv) + bati * 61.0);
            let vitrine = style == 4u && etage_n == 1.0;
            // Au château, de petites baies cintrées, rares et jamais au même endroit.
            let lancette = style == 5u && !fort;
            // L'ouverture de la baie dans sa travée, selon l'époque.
            var bas = vec2<f32>(1.15, 0.90);
            var haut = vec2<f32>(2.35, 2.28);
            if style == 0u {
                bas = vec2<f32>(1.28, 0.78);
                haut = vec2<f32>(2.22, 2.30);
            } else if style == 2u {
                bas = vec2<f32>(1.02, 0.98);
                haut = vec2<f32>(2.48, 2.20);
            }
            if vitrine {
                bas = vec2<f32>(0.22, 0.12);
                haut = vec2<f32>(3.28, 2.42);
            }
            var presente = true;
            if fort {
                let etage = floor(hauteur / 4.0);
                p = vec2<f32>(p.x, hauteur - 4.0 * etage);
                let arc = sqrt(max(1.0 - pow((p.x - 1.75) / 0.34, 2.0), 0.0));
                bas = vec2<f32>(1.41, 1.5);
                haut = vec2<f32>(2.09, 2.45 + 0.34 * arc);
                presente = etage >= 1.0 && hauteur - p.y + 3.2 < egout && hash12(vec2<f32>(travee_n + floor(3.0 * hn.x + 0.13) * 5.0, etage) + bati * 41.0) > 0.62;
            } else if lancette {
                // Une haute baie cintrée par travée, comptée depuis le sol et non par étage.
                let sommet = min(max(egout - 0.9, 3.0), 6.6);
                p = vec2<f32>(p.x, hauteur);
                let arc = sqrt(max(1.0 - pow((p.x - 1.75) / 0.46, 2.0), 0.0));
                bas = vec2<f32>(1.29, 1.6);
                haut = vec2<f32>(2.21, sommet - 0.75 + 0.75 * arc);
                presente = egout >= 3.0 && haut.y > bas.y;
            }
            // Fenêtres de toit et pignons : pas de baie au-dessus de la gouttière.
            presente = presente && (lancette || fort || etage_n <= etages);
            if presente {
                let volets = !vitrine && !lancette && !fort && ((style == 0u && bati < 0.68) || (style == 1u && bati < 0.45));
                let lv = 0.5 * (haut.x - bas.x);
                let vg = vec2<f32>(bas.x - lv - 0.02, bas.y);
                let vd = vec2<f32>(haut.x + 0.02, bas.y);
                let vt_taille = vec2<f32>(lv, haut.y - bas.y);
                var teintes_volets = array<vec3<f32>, 6>(
                    vec3<f32>(0.16, 0.26, 0.20), vec3<f32>(0.16, 0.23, 0.32), vec3<f32>(0.20, 0.10, 0.05),
                    vec3<f32>(0.22, 0.05, 0.05), vec3<f32>(0.66, 0.65, 0.60), vec3<f32>(0.33, 0.38, 0.40),
                );
                let teinte_volet = teintes_volets[u32(bati * 37.0) % 6u];
                if volets {
                    let ombre_volet = max(
                        couvre(p + vers_soleil * 0.05, vg, vg + vt_taille, fw + 0.02),
                        couvre(p + vers_soleil * 0.05, vd, vd + vt_taille, fw + 0.02),
                    );
                    let volet = couvre(p, vg, vg + vt_taille, fw) + couvre(p, vd, vd + vt_taille, fw);
                    if eclaire {
                        col *= 1.0 - 0.45 * ombre_volet * (1.0 - volet);
                    }
                    if volet > 0.0 {
                        let lame = fract(p.y / 0.085);
                        let jour = mix(0.62, 1.08, smoothstep(0.0, 0.55, lame));
                        // Persiennes à lames, ou planches à écharpe.
                        let detail = net(0.085, fw.y);
                        var bois_volet = teinte_volet * mix(0.92, jour, detail);
                        if style == 0u && bati < 0.3 {
                            let planche = smoothstep(0.0, 0.08, fract(p.x / 0.14));
                            let barre = couvre(vec2<f32>(0.0, fract((p.y - bas.y) / (haut.y - bas.y) * 2.0 + 0.3)), vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.12), vec2<f32>(0.01, fw.y));
                            bois_volet = teinte_volet * mix(0.92, mix(0.6, 1.0, planche) + 0.25 * barre, net(0.14, fw.x));
                        }
                        col = mix(col, bois_volet, volet);
                        norm = normalize(mix(norm, n, volet));
                        rug = mix(rug, 0.6, volet);
                    }
                }

                // Encadrement : pierre de taille sur l'ancien, enduit blanc parfois sur les autres.
                let pierre_autour = !fort && ((ancien && (code != 0 || bati > 0.35)) || code == 1);
                if pierre_autour && !vitrine {
                    let large = 0.15;
                    let autour = couvre(p, bas - vec2<f32>(large, 0.0), haut + vec2<f32>(large, large + 0.04), fw)
                        * (1.0 - couvre(p, bas, haut, fw));
                    // Harpes : un bloc sur deux dépasse dans le mur.
                    let harpe = couvre(p, vec2<f32>(bas.x - 0.30, bas.y), vec2<f32>(haut.x + 0.30, haut.y), fw)
                        * (1.0 - couvre(p, bas - vec2<f32>(large, 0.0), haut + vec2<f32>(large, 0.0), fw))
                        * step(0.5, fract(p.y / 0.56));
                    let cadre_pierre = max(autour, select(0.0, harpe, style == 0u));
                    col = mix(col, pierre_taille * (0.90 + 0.18 * hash12(floor(vec2<f32>(p.y / 0.28, p.x))  + baie)), cadre_pierre);
                    norm = normalize(mix(norm, n, cadre_pierre * 0.6));
                }
                // Appui en saillie et son ombre.
                if !vitrine && !fort {
                    let appui_bas = vec2<f32>(bas.x - 0.09, bas.y - 0.09);
                    let appui_haut = vec2<f32>(haut.x + 0.09, bas.y);
                    let appui = couvre(p, appui_bas, appui_haut, fw);
                    if eclaire {
                        let ombre_appui = couvre(p + vers_soleil * 0.07, appui_bas, appui_haut, fw + 0.02);
                        col *= 1.0 - 0.45 * ombre_appui * (1.0 - appui);
                    }
                    col = mix(col, vec3<f32>(0.62, 0.58, 0.50), appui);
                    // Coulure sale sous les bouts de l'appui.
                    let bout = max(1.0 - smoothstep(0.02, 0.10, abs(p.x - appui_bas.x - 0.04)), 1.0 - smoothstep(0.02, 0.10, abs(p.x - appui_haut.x + 0.04)));
                    col *= 1.0 - 0.14 * bout * smoothstep(bas.y - 0.85, bas.y - 0.09, p.y) * step(p.y, bas.y - 0.09) * net(0.12, fw.x);
                }
                // Coffre du volet roulant.
                if style == 2u {
                    let coffre = couvre(p, vec2<f32>(bas.x - 0.05, haut.y), vec2<f32>(haut.x + 0.05, haut.y + 0.19), fw);
                    col = mix(col, vec3<f32>(0.68, 0.67, 0.64), coffre);
                    norm = normalize(mix(norm, n, coffre));
                }
                // Enseigne au-dessus de la vitrine.
                if vitrine {
                    let bandeau = couvre(p, vec2<f32>(0.0, 2.50), vec2<f32>(3.5, 2.95), fw);
                    var enseignes = array<vec3<f32>, 4>(
                        vec3<f32>(0.20, 0.03, 0.025), vec3<f32>(0.02, 0.07, 0.16), vec3<f32>(0.025, 0.09, 0.05), vec3<f32>(0.05, 0.05, 0.055),
                    );
                    var fond = enseignes[u32(bati * 31.0) % 4u];
                    // Des lettres illisibles mais à leur place.
                    let lettre = step(0.45, hash12(floor(vec2<f32>(travers / 0.16, 3.0)) + bati)) * couvre(p, vec2<f32>(0.6, 2.60), vec2<f32>(2.9, 2.84), fw) * net(0.16, fw.x);
                    fond = mix(fond, vec3<f32>(0.75, 0.72, 0.60), lettre);
                    col = mix(col, fond, bandeau);
                    norm = normalize(mix(norm, n, bandeau));
                }

                // Ouverture : on suit le regard jusqu'au fond du tableau (menuiserie et vitre) ou jusqu'à un côté.
                let trou = couvre(p, bas, haut, fw);
                if trou > 0.0 {
                    let dedans = clamp(p, bas, max(haut, bas));
                    let fond = dedans + glisse * CREUX;
                    var f = 1.0;
                    var face = vec3<f32>(0.0);
                    if fond.x < bas.x {
                        f = (dedans.x - bas.x) / max(dedans.x - fond.x, 1.0e-4);
                        face = t3;
                    } else if fond.x > haut.x {
                        f = (haut.x - dedans.x) / max(fond.x - dedans.x, 1.0e-4);
                        face = -t3;
                    }
                    if fond.y < bas.y {
                        let fy = (dedans.y - bas.y) / max(dedans.y - fond.y, 1.0e-4);
                        if fy < f {
                            f = fy;
                            face = vec3<f32>(0.0, 1.0, 0.0);
                        }
                    } else if fond.y > haut.y {
                        let fy = (haut.y - dedans.y) / max(fond.y - dedans.y, 1.0e-4);
                        if fy < f {
                            f = fy;
                            face = vec3<f32>(0.0, -1.0, 0.0);
                        }
                    }
                    let touche = mix(dedans, fond, f);
                    let profondeur = CREUX * f;
                    // Le soleil atteint ce point s'il repasse par l'ouverture.
                    let ombre = select(1.0, mix(0.38, 1.0, couvre(touche + vers_soleil * profondeur, bas, haut, vec2<f32>(0.03))), eclaire);
                    var dans: vec3<f32>;
                    var n_dans = n;
                    var r_dans = 0.9;
                    var refl_dans = pbr_input.material.reflectance;
                    if dot(face, face) > 0.0 {
                        // Tableau (côtés), dessus d'appui ou dessous de linteau.
                        dans = select(teinte * 0.82, vec3<f32>(0.62, 0.58, 0.50), face.y > 0.5);
                        if pierre_autour {
                            dans = pierre_taille * select(0.88, 1.08, face.y > 0.5);
                        }
                        dans *= 1.0 - 0.25 * f;
                        n_dans = face;
                    } else {
                        // Menuiserie : dormant, montants et traverses ; derrière, la vitre.
                        let m = touche - bas;
                        let t = max(haut - bas, vec2<f32>(0.1));
                        let bord = min(min(m.x, t.x - m.x), min(m.y, t.y - m.y));
                        var cadre = 1.0 - smoothstep(0.055, 0.065, bord);
                        var bois = select(vec3<f32>(0.70, 0.69, 0.65), vec3<f32>(0.20, 0.11, 0.05), fract(bati * 13.7) > 0.75);
                        if vitrine {
                            cadre = max(cadre, 1.0 - smoothstep(0.02, 0.035, abs(fract(m.x / 1.02 + 0.5) - 0.5) * 1.02));
                            bois = vec3<f32>(0.04, 0.045, 0.05);
                        } else if lancette {
                            // Vitrail : un réseau de plombs.
                            let maille = min(abs(fract((m.x + m.y) / 0.17) - 0.5), abs(fract((m.x - m.y) / 0.17) - 0.5));
                            cadre = max(cadre, (1.0 - smoothstep(0.05, 0.12, maille)) * net(0.17, fw.x));
                            cadre = max(cadre, 1.0 - smoothstep(0.035, 0.05, abs(m.x - 0.5 * t.x)));
                            bois = vec3<f32>(0.05, 0.05, 0.05);
                        } else {
                            cadre = max(cadre, 1.0 - smoothstep(0.022, 0.032, abs(m.x - 0.5 * t.x)));
                            if style == 0u {
                                // Petits carreaux : deux traverses.
                                cadre = max(cadre, 1.0 - smoothstep(0.013, 0.022, abs(m.y - 0.34 * t.y)));
                                cadre = max(cadre, 1.0 - smoothstep(0.013, 0.022, abs(m.y - 0.67 * t.y)));
                            } else if style == 1u {
                                cadre = max(cadre, 1.0 - smoothstep(0.016, 0.026, abs(m.y - 0.68 * t.y)));
                            } else {
                                bois = select(vec3<f32>(0.76, 0.76, 0.74), vec3<f32>(0.05, 0.055, 0.065), fract(bati * 13.7) > 0.8);
                            }
                        }
                        // Derrière la vitre : la pièce, et des rideaux ou un voilage.
                        let graine = fract(baie * 9.17);
                        var interieur = piece(vec2<f32>(touche.x, select(touche.y, fract(in.uv.y) * TRAVEE.y, lancette)), vec3<f32>(-vt.x, -vt.y, max(vt.z, 0.05)), graine);
                        interieur = mix(interieur, vec3<f32>(0.022, 0.025, 0.030), smoothstep(0.015, 0.07, max(fw.x, fw.y)));
                        if fort {
                            interieur = vec3<f32>(0.012);
                            cadre = 1.0 - smoothstep(0.04, 0.05, bord);
                        }
                        if lancette {
                            interieur = vec3<f32>(0.02, 0.03, 0.06) + 0.05 * vec3<f32>(hash12(floor(m * 7.0)), hash12(floor(m * 7.0) + 9.0), 0.4);
                        }
                        var rideau = 0.0;
                        if !vitrine && !lancette && !fort {
                            let ouvert = 0.12 + 0.3 * fract(baie * 7.3);
                            let x = m.x / t.x;
                            rideau = select(0.0, 1.0, (x < ouvert * step(0.3, baie)) || (x > 1.0 - ouvert * step(baie, 0.75)));
                            let pli = 0.8 + 0.2 * sin(x * 70.0 + baie * 9.0);
                            interieur = mix(interieur, vec3<f32>(0.30, 0.27, 0.22) * pli, rideau * 0.8);
                        }
                        dans = mix(interieur, bois, cadre);
                        r_dans = mix(0.04, 0.55, cadre);
                        refl_dans = mix(vec3<f32>(0.75), pbr_input.material.reflectance, cadre);
                        // Volet roulant plus ou moins descendu, juste devant la vitre.
                        if style == 2u {
                            let descendu = select(0.0, fract(baie * 3.7), fract(baie * 5.1) > 0.55);
                            if descendu > 0.0 {
                                let tablier = smoothstep(-0.005, 0.005, m.y - t.y * (1.0 - descendu));
                                let lame = mix(0.93, 0.72 + 0.28 * smoothstep(0.0, 0.5, fract(m.y / 0.055)), net(0.055, fw.y));
                                dans = mix(dans, vec3<f32>(0.64, 0.64, 0.62) * lame, tablier);
                                r_dans = mix(r_dans, 0.5, tablier);
                                refl_dans = mix(refl_dans, pbr_input.material.reflectance, tablier);
                            }
                        }
                        // La nuit, certaines pièces sont allumées.
                        if soleil.y < 0.03 && !fort && (baie > 0.55 || vitrine) {
                            lueur = vec3<f32>(0.55, 0.36, 0.14) * (1.0 - cadre) * (0.4 + 0.6 * rideau + interieur.r);
                        }
                    }
                    col = mix(col, dans * ombre, trou);
                    norm = normalize(mix(norm, n_dans, trou));
                    rug = mix(rug, r_dans, trou);
                    refl = mix(refl, refl_dans, trou);
                    lueur *= trou;
                }
                part = select(select(0.14, 0.26, volets), 0.45, vitrine);
                if lancette {
                    part = 0.08;
                }
                if fort {
                    part = 0.02;
                }
            }
        }
        // L'ombre du débord de toit sur le haut du mur.
        if etages >= 1.0 {
            col *= mix(0.60, 1.0, smoothstep(-0.05, 0.55, egout - hauteur));
        }

        // Au loin : la moyenne du mur et de ses percements.
        let fond_loin = mix(pbr_input.material.base_color.rgb, vec3<f32>(0.04), part);
        pbr_input.material.base_color = vec4<f32>(mix(col, fond_loin, loin), 1.0);
        pbr_input.N = normalize(mix(norm, n, loin));
        pbr_input.material.perceptual_roughness = mix(rug, 0.85, loin);
        pbr_input.material.reflectance = mix(refl, pbr_input.material.reflectance, loin);
        pbr_input.material.emissive = vec4<f32>(pbr_input.material.emissive.rgb + lueur * (1.0 - loin), pbr_input.material.emissive.a);
    }

    // ------------------------------------------------------------------------------------- vitres des volumes et toits
    // Vitres posées en géométrie (balcons, portes) : reconnues à leur bleu sombre, reflet de ciel.
    let lum = dot(teinte, vec3<f32>(0.2126, 0.7152, 0.0722));
    if mur > 0.5 && all(abs(in.uv - vec2<f32>(0.04)) < vec2<f32>(1.0e-3)) && lum < 0.09 && teinte.b > teinte.r + 0.01 {
        pbr_input.material.base_color = vec4<f32>(teinte, 1.0);
        pbr_input.material.perceptual_roughness = 0.06;
        pbr_input.material.reflectance = vec3<f32>(0.92);
        pbr_input.N = n;
    }
    // Toits plats : gravillons, joints de membrane (4 × 8 m).
    let flat_w = smoothstep(0.955, 0.985, n.y);
    if flat && flat_w > 0.01 && fade > 0.0 {
        let gravel = 0.88 + 0.24 * hash12(floor(p_all * 5.5));
        let seam_u = fract(p_all.x / 4.0);
        let seam_v = fract(p_all.y / 8.0);
        let seam = mix(0.84, 1.0, smoothstep(0.0, 0.035, min(min(seam_u, 1.0 - seam_u), min(seam_v, 1.0 - seam_v))));
        let panel_var = 0.95 + 0.10 * hash12(floor(vec2<f32>(p_all.x / 4.0, p_all.y / 8.0)));
        let flat_k = flat_w * fade * clamp(1.0 - smoothstep(0.35, 1.0, pixel_m), 0.25, 1.0);
        let detail = mix(1.0, gravel * seam * panel_var, flat_k * 0.85);
        pbr_input.material.base_color = vec4<f32>(pbr_input.material.base_color.rgb * detail, 1.0);
        pbr_input.material.perceptual_roughness = mix(
            pbr_input.material.perceptual_roughness,
            0.84 + 0.08 * hash12(floor(p_all * 2.0)),
            flat_w,
        );
    }

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = eclairer_mat(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
