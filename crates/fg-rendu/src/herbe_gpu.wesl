// Herbe entièrement placée par la carte graphique. Le maillage n'est qu'une grille d'indices (un brin = cinq sommets) ;
// ici, chaque brin se replie autour de la caméra (grille torique), prend l'altitude des triangles affichés, la couleur de
// la photo aérienne à son pied, et disparaît sur les revêtements et sur ce qui n'est pas vert. Aucun calcul par image côté
// processeur, et rien à charger en se déplaçant.
import bevy_pbr::render::{
    forward_io::FragmentOutput,
    mesh_functions,
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{view, lights},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    shadows::fetch_directional_shadow,
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    pbr_functions::main_pass_post_lighting_processing,
};

struct Herbe {
    // x : écart entre brins (m), y : rayon intérieur, z : rayon extérieur, w : largeur d'un brin au pied (m).
    anneau: vec4<f32>,
    // x : côté de la grille (brins), y : côté de la photo fine (m), z : 1 si les cartes des revêtements sont là,
    // w : demi-côté, en mailles de 16 m, de la carte des altitudes.
    grille: vec4<f32>,
    // xy : origine de rendu en repère local (m, est puis nord).
    origine: vec4<f32>,
    // x : temps (s), y : amplitude du vent à la pointe (m).
    vent: vec4<f32>,
    // Le vent de la météo : xy direction (x, z de rendu), z chemin parcouru par les rafales (m), w force de 0 à 1.
    brise: vec4<f32>,
    // Souffle d'hélice ou passage rasant : xy position (x, z de rendu), z : rayon (m), w : force (m).
    souffle: vec4<f32>,
    // Carte des ombres de nuages : xy centre (x, z), z : 1 / côté, w : force.
    ombre: vec4<f32>,
    // Bande en herbe : xy milieu (x, z de rendu), zw : direction de son axe.
    piste: vec4<f32>,
    // x : demi-longueur, y : demi-largeur, w : marge de la plateforme (m) ; y = 0 sans bande.
    piste_dim: vec4<f32>,
    // x : 1 / côté de la carte des champs (m), y : 1 si elle est là, z : part de la floraison (0 à 1, selon le mois),
    // w : hauteur des brins au mois (1 en juin).
    parc: vec4<f32>,
    // Le mois : xyz teinte de l'herbe, w part d'herbe sèche.
    saison: vec4<f32>,
    // Par famille de culture : couleur du mois (linéaire) et motif (w).
    cultures: array<vec4<f32>, 12>,
    // Plante debout : x hauteur (m), y largeur des brins, z écart entre rangs (m).
    plantes: array<vec4<f32>, 12>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> herbe: Herbe;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var photo_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var lisse: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var sols_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var altitudes: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var ombre_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var parc_tex: texture_2d<f32>;

struct Sommet {
    @builtin(instance_index) instance: u32,
    // x, z : indices du brin dans la grille ; y : sommet du brin (0 et 1 au pied, 2 et 3 au milieu, 4 à la pointe).
    @location(0) position: vec3<f32>,
}

struct Brin {
    @builtin(position) position: vec4<f32>,
    @location(0) monde: vec4<f32>,
    // xyz : couleur linéaire ; w : hauteur relative dans le brin.
    @location(1) couleur: vec4<f32>,
    // Normale du brin, bombée sur ses bords et redressée vers le ciel au loin.
    @location(2) normale: vec3<f32>,
}

fn hache(p: vec2<i32>, sel: u32) -> vec4<f32> {
    var h = vec4<u32>(bitcast<u32>(p.x), bitcast<u32>(p.y), sel, sel ^ 0x9e3779b9u) * 1664525u + 1013904223u;
    h.x += h.y * h.w; h.y += h.z * h.x; h.z += h.x * h.y; h.w += h.y * h.z;
    h = h ^ (h >> vec4<u32>(16u));
    h.x += h.y * h.w; h.y += h.z * h.x; h.z += h.x * h.y; h.w += h.y * h.z;
    return vec4<f32>(h >> vec4<u32>(8u)) / 16777216.0;
}

// Altitude de la surface affichée : triangles de 16 m, découpés comme le maillage du terrain, autour de `origine.zw`.
fn altitude(local: vec2<f32>) -> f32 {
    let u = (local - herbe.origine.zw) / 16.0 + vec2<f32>(herbe.grille.w);
    let i = floor(u);
    let t = u - i;
    let max_i = i32(textureDimensions(altitudes).x) - 1;
    let k = clamp(vec2<i32>(i), vec2<i32>(0), vec2<i32>(max_i - 1));
    let b = textureLoad(altitudes, k + vec2<i32>(1, 0), 0).r;
    let c = textureLoad(altitudes, k + vec2<i32>(0, 1), 0).r;
    if t.x + t.y <= 1.0 {
        let a = textureLoad(altitudes, k, 0).r;
        return a + (b - a) * t.x + (c - a) * t.y;
    }
    let d = textureLoad(altitudes, k + vec2<i32>(1, 1), 0).r;
    return d + (c - d) * (1.0 - t.x) + (b - d) * (1.0 - t.y);
}

fn cache() -> Brin {
    var out: Brin;
    out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.monde = vec4<f32>(0.0);
    out.couleur = vec4<f32>(0.0);
    out.normale = vec3<f32>(0.0, 1.0, 0.0);
    return out;
}

// Case de la carte des champs : deux octets lus comme un entier (voir `fg_zone::parcelles`).
// x : famille de culture, y : sens du travail (rad), z : hasard de la parcelle (0 à 1), w : distance au bord (m).
fn parcelle(t: vec4<f32>) -> vec4<f32> {
    let v = u32(t.r * 255.0 + 0.5) | (u32(t.g * 255.0 + 0.5) << 8u);
    return vec4<f32>(f32(v & 15u), f32((v >> 4u) & 31u) * (3.1415927 / 32.0), (f32((v >> 9u) & 7u) + 0.5) / 8.0, f32(v >> 12u));
}

@vertex
fn vertex(s: Sommet) -> Brin {
    let ecart = herbe.anneau.x;
    let tour = herbe.grille.x * ecart;
    let oeil = vec2<f32>(view.world_position.x + herbe.origine.x, herbe.origine.y - view.world_position.z);
    var cellule = s.position.xz;
    // Gabarit partagé. Un MeshTag est propre à l'entité, même si le moteur réordonne les instances.
    if s.position.z < 0.0 {
        // Tuile de 32 × 32 brins (voir `herbe_gpu.rs`).
        let n = u32(herbe.grille.x);
        let tuile = mesh_functions::get_tag(s.instance);
        let brin = u32(s.position.x);
        let place = vec2<u32>((tuile & 0xffffu) * 32u + brin % 32u, (tuile >> 16u) * 32u + brin / 32u);
        if place.x >= n || place.y >= n {
            return cache();
        }
        cellule = vec2<f32>(place);
    }
    let g = cellule * ecart;
    let replie = g + floor((oeil - g) / tour + vec2<f32>(0.5)) * tour;
    let id = vec2<i32>(round(replie / ecart));
    let sel = u32(ecart * 1000.0);
    let h1 = hache(id, sel);
    var pied = replie + (h1.xy - 0.5) * ecart * 1.3;
    // Champ cultivé : la famille de la parcelle au pied (sa lisière reste en herbe).
    var famille = 0;
    var plante = vec4<f32>(0.0);
    var motif = 0.0;
    var teinte = vec3<f32>(0.0);
    if herbe.parc.y > 0.5 {
        let uv_p = vec2<f32>(pied.x * herbe.parc.x + 0.5, 0.5 - pied.y * herbe.parc.x);
        if all(uv_p > vec2<f32>(0.0)) && all(uv_p < vec2<f32>(1.0)) {
            let texel = textureLoad(parc_tex, vec2<i32>(uv_p * vec2<f32>(textureDimensions(parc_tex))), 0);
            let info = parcelle(texel);
            let f = min(i32(info.x), 11);
            if f > 0 && info.w > 2.5 {
                famille = f;
                plante = herbe.plantes[f];
                teinte = herbe.cultures[f].rgb;
                motif = herbe.cultures[f].w;
                // Rangs (maïs, tournesol, betteraves, chaumes) : le pied se range sur sa ligne.
                let angle = info.y;
                let perp = vec2<f32>(-sin(angle), cos(angle));
                let travers_champ = dot(pied, perp);
                if plante.z > 0.0 {
                    pied += perp * (round(travers_champ / plante.z) * plante.z - travers_champ) * 0.82;
                }
                // Traces du pulvérisateur, les mêmes qu'au sol.
                let voie = select(24.0, 36.0, info.z > 0.5);
                let u = fract(dot(pied, perp) / voie + info.z * 7.0) * voie;
                if motif >= 0.5 && motif < 4.5 && abs(abs(u - 0.5 * voie) - 0.9) < 0.27 {
                    return cache();
                }
            }
        }
    }
    let d = distance(pied, oeil);

    // Chaque brin a son propre seuil : les anneaux se fondent l'un dans l'autre sans bord visible.
    var garde = 1.0 - smoothstep(herbe.anneau.z * 0.7, herbe.anneau.z, d);
    if herbe.anneau.y > 0.0 {
        garde *= smoothstep(herbe.anneau.y * 0.7, herbe.anneau.y, d);
    }
    if h1.z >= garde {
        return cache();
    }
    // Hors du cadre : le reste du calcul est inutile. Les marges couvrent la largeur d'un brin penché et la hauteur des
    // cultures hautes ; au pied de la caméra, on ne teste pas.
    let pied_rendu = vec2<f32>(pied.x - herbe.origine.x, herbe.origine.y - pied.y);
    let sol = altitude(pied);
    if d > 3.0 {
        let c = position_world_to_clip(vec3<f32>(pied_rendu.x, sol + 0.3, pied_rendu.y));
        if c.w < 0.0 || abs(c.x) > 1.08 * c.w + 0.7 || abs(c.y) > 1.1 * c.w + 4.5 {
            return cache();
        }
    }
    let uv = vec2<f32>(pied.x / herbe.grille.y + 0.5, 0.5 - pied.y / herbe.grille.y);
    // Hors de la photo fine, seules les cultures poussent ici (l'herbe vient alors du processeur).
    let dans_photo = all(uv > vec2<f32>(0.002)) && all(uv < vec2<f32>(0.998));
    if !dans_photo && famille == 0 {
        return cache();
    }
    if dans_photo && herbe.grille.z > 0.5 {
        // Même règle que `CarteSols::nu` : bitume, gravier, ornières des chemins et sentiers restent nus.
        let v = (textureSampleLevel(sols_tex, lisse, uv, 0.0) * 255.0 - 128.0) / 16.0;
        if v.x > -0.1 || v.y > -0.1 || abs((1.5 - v.z) - 0.75) < 0.35 || v.w > 0.0 {
            return cache();
        }
    }
    // Couleur de la photo sur un mètre autour du pied, et part de vert (règle de `herbe::is_grass`, adoucie).
    let photo = textureSampleLevel(photo_tex, lisse, uv, 2.0).rgb;
    let c = pow(photo, vec3<f32>(1.0 / 2.2)) * 255.0;
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let vert = c.g - 0.5 * (c.r + c.b);
    let part = smoothstep(3.0, 11.0, vert) * smoothstep(-9.0, -1.0, c.g - c.r) * smoothstep(30.0, 45.0, lum)
        * (1.0 - smoothstep(180.0, 200.0, lum));
    let h2 = hache(id, sel + 1u);
    // Dans un champ, c'est la culture qui décide, pas la couleur de la photo.
    if famille == 0 && h2.x >= part {
        return cache();
    }

    // Tondue sur la bande et la plateforme, plus haute autour ; des touffes par plaques.
    var tondu = 0.0;
    if herbe.piste_dim.y > 0.0 {
        let q = pied_rendu - herbe.piste.xy;
        let le_long = abs(dot(q, herbe.piste.zw)) - herbe.piste_dim.x;
        let travers = abs(dot(q, vec2<f32>(-herbe.piste.w, herbe.piste.z))) - herbe.piste_dim.y;
        let marge = max(herbe.piste_dim.w, 1.0);
        tondu = 1.0 - smoothstep(marge * 0.7, marge, max(le_long, travers));
    }
    let h3 = hache(vec2<i32>(floor(pied / 1.7)), 77u);
    let cultive = famille > 0 && tondu < 0.5;
    let hd = hache(id, sel + 2u);
    // Touffe (~55 cm) : ses brins partagent hauteur, teinte et inclinaison. Le bord est brouillé brin par brin.
    let case_t = floor((pied + (hd.zw - 0.5) * 0.35) / 0.55);
    let tf = hache(vec2<i32>(case_t), 53u);
    let coeur = (case_t + vec2<f32>(0.5) + (tf.xy - 0.5) * 0.6) * 0.55;
    var eventail = vec2<f32>(0.0);
    if !cultive {
        let ecart_coeur = pied - coeur;
        eventail = ecart_coeur / max(length(ecart_coeur), 0.05);
        // Sous les pieds, les brins se serrent un peu autour du cœur de la touffe.
        if herbe.anneau.y == 0.0 {
            pied = mix(pied, coeur, 0.22 * tf.z);
        }
    }
    let haute = smoothstep(0.55, 0.95, h3.x);
    var hauteur = mix(mix(0.13, 0.32, h2.y) * (0.7 + 0.9 * tf.w * tf.w) + 0.16 * haute,
        mix(0.09, 0.19, h2.y) * (0.8 + 0.4 * tf.w), tondu) * herbe.parc.w;
    // Au loin, les brins restants représentent des touffes.
    if herbe.anneau.y > 0.0 {
        hauteur *= 1.15;
    }
    // Au loin le pré s'aplatit dans le sol : des brins hauts et isolés y dessinaient une bande de petits cônes.
    if !cultive {
        hauteur *= mix(1.0, 0.55, smoothstep(9.0, 30.0, d));
    }
    var largeur = herbe.anneau.w * (0.7 + 0.6 * h2.z);
    if cultive {
        // Sol nu, ou semis clairsemé.
        if plante.x <= 0.0 {
            return cache();
        }
        let vagues = hache(vec2<i32>(floor(pied / 6.0)), 91u).x;
        hauteur = plante.x * (0.86 + 0.28 * h2.y) * (0.9 + 0.2 * vagues);
        if herbe.anneau.y > 0.0 {
            hauteur *= 1.04;
        }
        largeur *= plante.y;
    }
    // Pâquerettes et pissenlits : par plaques (celles des touffes hautes), au printemps surtout.
    let part_fleurs = herbe.parc.z * select(0.0012, 0.045, h3.y > 0.80);
    let fleur = !cultive && herbe.anneau.y == 0.0 && h2.w > 1.0 - part_fleurs;
    // Hampes à épi : quelques tiges de graminées montent au-dessus du pré, par plaques, hors des bandes tondues.
    let hampe = !cultive && !fleur && tondu < 0.5 && herbe.anneau.y == 0.0 && h3.w > 0.45
        && h1.w * 997.0 % 1.0 > 0.965 && herbe.saison.w < 0.95;
    if hampe {
        hauteur *= 1.55 + 0.5 * h2.y;
        largeur *= 0.55;
    }
    // Épis et fleurs de culture : la tige est fine et s'élargit près de la tête.
    let tete = hampe || (cultive && motif > 2.5 && motif < 4.5);

    // La touffe a pu rapprocher le pied de son cœur.
    let pied_rendu2 = vec2<f32>(pied.x - herbe.origine.x, herbe.origine.y - pied.y);
    let cap = h1.w * 6.2831853;
    var travers = vec2<f32>(cos(cap), sin(cap));
    // Vu par la tranche, un brin disparaîtrait : il se tourne un peu vers le regard.
    let regard = normalize(pied_rendu2 - view.world_position.xz + vec2<f32>(1e-4, 0.0));
    let face = vec2<f32>(-regard.y, regard.x) * select(-1.0, 1.0, travers.y * regard.x - travers.x * regard.y >= 0.0);
    travers = normalize(mix(travers, face, 0.8 * smoothstep(0.55, 1.0, abs(dot(travers, regard)))));
    var penche = (hd.xy - 0.5) * select(1.45, 0.45, cultive) * hauteur;
    // La touffe s'ouvre en éventail (est, nord → x, z de rendu).
    penche += vec2<f32>(eventail.x, -eventail.y) * 0.42 * hauteur * (0.4 + h1.z);

    let sommet = u32(s.position.y + 0.5);
    var t = 0.0;
    var demi = 0.5 * largeur;
    if sommet == 2u || sommet == 3u {
        t = 0.55;
        demi *= 0.72;
    } else if sommet == 4u {
        t = 1.0;
        demi = 0.0;
    }
    if tete {
        if sommet < 2u {
            demi = 0.2 * largeur;
        } else if sommet < 4u {
            t = 0.8;
            demi = select(0.75, 1.15, hampe) * largeur;
        }
    }
    var cote = 0.0;
    if sommet == 0u || sommet == 2u {
        cote = -1.0;
    } else if sommet < 4u {
        cote = 1.0;
    }
    // (À quelques centimètres près, l'altitude prise plus haut reste la bonne.)
    var p = vec3<f32>(pied_rendu2.x, sol - 0.015, pied_rendu2.y);
    // Jamais plus fin que le pixel : sinon le pré scintille.
    let loin_oeil = distance(p, view.world_position.xyz);
    let pixel = loin_oeil * 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
    if sommet < 4u {
        demi = max(demi, 0.42 * pixel);
    }
    p += vec3<f32>(travers.x, 0.0, travers.y) * demi * cote;
    // Le brin se courbe : la pointe penche et redescend un peu.
    // L'herbe folle retombe plus qu'une tige de culture.
    var chute = select(0.14 + 0.46 * hd.z * hd.z, 0.18, cultive);
    if hampe {
        chute = 0.12;
    }
    p += vec3<f32>(penche.x * t * t, hauteur * (t - chute * t * t), penche.y * t * t);
    if fleur {
        // Une fleur : un petit losange d'environ 3 cm au sommet de l'herbe, incliné vers l'œil (à plat, on ne verrait
        // qu'un trait).
        let r = max(0.017, 0.9 * pixel);
        var coin = vec2<f32>(r, 0.0);
        if sommet == 0u {
            coin = vec2<f32>(-r, 0.0);
        } else if sommet == 1u {
            coin = vec2<f32>(0.0, -r);
        } else if sommet == 2u {
            coin = vec2<f32>(0.0, r);
        }
        let droite = vec3<f32>(-regard.y, 0.0, regard.x);
        let haut = normalize(vec3<f32>(regard.x * 0.6, 0.8, regard.y * 0.6));
        p = vec3<f32>(pied_rendu2.x, sol + 0.95 * hauteur, pied_rendu2.y) + droite * coin.x + haut * coin.y;
        t = 1.0;
    }

    let phase = p.x * 0.31 + p.z * 0.23;
    let temps = herbe.vent.x;
    let rafale = sin(temps * 1.6 + phase) + 0.5 * sin(temps * 2.9 + phase * 2.1 + 1.3);
    let prise = herbe.vent.y * t * t * min(hauteur * 6.0, 1.0);
    // Vagues de rafales qui descendent le vent (12 m de crête à crête, NON VÉRIFIÉ) : l'herbe se couche avec elles.
    let le_long = dot(p.xz, herbe.brise.xy);
    let en_travers = dot(p.xz, vec2<f32>(-herbe.brise.y, herbe.brise.x));
    let vague = sin((le_long - herbe.brise.z) * 0.5235988 + 2.0 * sin(en_travers * 0.19));
    let couche = prise * herbe.brise.w * (2.6 + 2.0 * vague);
    let agite = prise * (0.3 + 0.7 * herbe.brise.w);
    p.x += herbe.brise.x * couche + agite * rafale;
    p.z += herbe.brise.y * couche + agite * 0.6 * sin(temps * 1.2 + phase * 0.8);
    p.y -= 0.3 * couche;
    if herbe.souffle.w > 0.001 && herbe.souffle.z > 0.5 {
        let v = p.xz - herbe.souffle.xy;
        let dist = length(v);
        if dist < herbe.souffle.z && dist > 0.05 {
            let k = 1.0 - dist / herbe.souffle.z;
            let pousse = k * k * t * herbe.souffle.w;
            p += vec3<f32>(v.x / dist * pousse, -pousse * 0.35, v.y / dist * pousse);
        }
    }

    // Pied à l'ombre du couvert, pointe éclairée ; teintes variées par touffe et par brin, plaques de brins secs.
    let n = hache(id, sel + 3u);
    // La photo aérienne est voilée et grise : de près, l'herbe retrouve son vert, à clarté égale.
    let clarte = dot(photo, vec3<f32>(0.2126, 0.7152, 0.0722));
    let franc = mix(photo, vec3<f32>(0.72, 1.22, 0.30) * clarte, 0.6 * (1.0 - herbe.saison.w)) * herbe.saison.xyz;
    var moyen = franc;
    var couleur = franc * mix(0.58, 1.52, t) * (0.86 + 0.28 * n.x) * (0.84 + 0.32 * tf.y);
    couleur *= mix(vec3<f32>(0.84, 1.04, 0.98), vec3<f32>(1.20, 1.04, 0.74), tf.x * 0.75 + n.y * 0.25);
    let sec = smoothstep(0.6, 1.0, h3.z);
    if n.z > 0.975 - 0.22 * sec - 0.5 * herbe.saison.w {
        couleur = mix(couleur, vec3<f32>(1.30, 1.08, 0.55) * dot(couleur, vec3<f32>(0.3, 0.6, 0.1)), 0.45);
    }
    if cultive {
        moyen = teinte;
        couleur = teinte * mix(0.50, 1.35, t * t) * (0.82 + 0.36 * n.x);
        couleur *= mix(vec3<f32>(0.90, 1.05, 0.92), vec3<f32>(1.10, 1.0, 0.88), n.y);
        // En fleur : tiges vertes, seules les têtes portent la couleur.
        if motif > 2.5 && motif < 3.5 && t < 0.7 {
            couleur = vec3<f32>(0.060, 0.115, 0.028) * (0.6 + t);
        }
    }

    // Normale : celle du brin courbé, tournée vers l'œil, bombée sur les bords.
    let large = vec3<f32>(travers.x, 0.0, travers.y);
    let fil = vec3<f32>(penche.x * 2.0 * t, hauteur * (1.0 - 2.0 * chute * t), penche.y * 2.0 * t);
    var normale = normalize(cross(large, fil));
    if dot(normale, view.world_position.xyz - p) < 0.0 {
        normale = -normale;
    }
    normale = normalize(normale + large * cote * 0.55);
    if hampe && t > 0.5 {
        // Épi mûr : paille claire.
        couleur = mix(couleur, vec3<f32>(1.55, 1.30, 0.66) * dot(moyen, vec3<f32>(0.3, 0.6, 0.1)), 0.75);
    }
    // De loin, les brins se fondent en une nappe : couleur et lumière moyennes, plus de grain isolé. La moyenne rejoint
    // la couleur de la photo, celle du sol, pour que la limite des anneaux ne se voie pas.
    moyen = mix(moyen, select(photo, teinte, cultive), 0.9 * smoothstep(6.0, 20.0, loin_oeil));
    let fondu = smoothstep(5.0, 30.0, loin_oeil);
    couleur = mix(couleur, moyen, fondu * 0.90);
    normale = normalize(mix(normale, vec3<f32>(0.0, 1.0, 0.0), fondu));
    if fleur {
        couleur = select(vec3<f32>(0.66, 0.66, 0.58), vec3<f32>(0.72, 0.50, 0.02), h3.w > 0.66);
        normale = vec3<f32>(0.0, 1.0, 0.0);
    }

    var out: Brin;
    out.monde = vec4<f32>(p, 1.0);
    out.position = position_world_to_clip(p);
    out.couleur = vec4<f32>(couleur, t * (1.0 - fondu));
    out.normale = normale;
    return out;
}

@fragment
fn fragment(e: Brin) -> FragmentOutput {
    var pbr = pbr_input_new();
    pbr.frag_coord = e.position;
    pbr.world_position = e.monde;
    pbr.material.flags |= STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    var rgb = e.couleur.rgb;
    let uv = (e.monde.xz - herbe.ombre.xy) * herbe.ombre.z + vec2<f32>(0.5);
    if herbe.ombre.w > 0.0 && all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) {
        rgb *= 1.0 - herbe.ombre.w * textureSampleLevel(ombre_tex, lisse, uv, 0.0).r;
    }
    if lights.n_directional_lights > 0u {
        let soleil = lights.directional_lights[0].direction_to_light;
        let vers = normalize(e.monde.xyz - view.world_position.xyz);
        let n = normalize(e.normale);
        // Relief : la face tournée au soleil s'éclaire. Le ciel remplit le reste, et la moyenne reste celle du sol.
        rgb *= 0.66 + 0.46 * max(dot(normalize(n + vec3<f32>(0.0, 1.1, 0.0)), soleil), 0.0);
        // Contre-jour : la lumière traverse le brin, en vert-jaune.
        let contre = pow(max(dot(vers, soleil), 0.0), 4.0);
        let dos = max(-dot(n, soleil), 0.0);
        rgb *= vec3<f32>(1.0) + vec3<f32>(0.70, 0.80, 0.25) * (contre + 0.5 * dos) * e.couleur.w;
        var au_soleil = 1.0;
        if (lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            let view_z = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z,
                view.view_from_world[2].z, view.view_from_world[3].z), e.monde);
            au_soleil = fetch_directional_shadow(0u, e.monde, vec3<f32>(0.0, 1.0, 0.0), view_z, e.position.xy);
            // Comme le sol : une ombre reste éclairée par le ciel.
            rgb *= mix(vec3<f32>(0.50, 0.56, 0.68), vec3<f32>(1.0), au_soleil);
        }
        // Reflet de la cuticule cirée, vers le haut des brins proches.
        let demi_voie = normalize(soleil - vers);
        let reflet = pow(max(dot(n, demi_voie), 0.0), 40.0) * e.couleur.w * au_soleil;
        rgb += vec3<f32>(0.050, 0.058, 0.042) * reflet;
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, vec4<f32>(rgb, 1.0));
    return out;
}
