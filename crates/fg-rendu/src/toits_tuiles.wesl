// Façades et toits, avec des matières **fabriquées par le jeu** (`fg_zone::matieres`) : brique, pierre, enduit et béton sur
// les murs, tuiles et ardoises sur les pans. Les fenêtres sont en creux (parallaxe analytique : embrasures, appui,
// linteau, menuiserie, vitre, rideaux), le soleil y porte ombre, et les volets sont en relief. Au loin, tout se fond dans
// la teinte moyenne du mur : rien ne scintille. Dimensions de fenêtres et couleurs : valeurs d'habillage, NON VÉRIFIÉES.
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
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
// Couches : 0 enduit, 1 brique, 2 pierre, 3 béton, 4 tuile, 5 ardoise. `relief` : normale en RVB.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var matieres_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var matieres_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var reliefs_tex: texture_2d_array<f32>;

// Largeur au sol (m) d'une tuile de chaque matière (`Genre::cote_m`).
const COTES = array<f32, 6>(2.0, 1.2, 1.6, 2.4, 1.36, 1.32);
// Les matières à teinter sont claires mais pas blanches : ce gain les ramène à la teinte choisie.
const GAINS = array<f32, 6>(1.25, 1.0, 1.0, 1.35, 1.4, 1.4);

// Une travée de façade (m) et une fenêtre : bas et haut de l'ouverture, profondeur du tableau.
const TRAVEE = vec2<f32>(3.5, 3.0);
const BAIE_BAS = vec2<f32>(1.175, 0.92);
const BAIE_HAUT = vec2<f32>(2.325, 2.27);
const CREUX = 0.14;

fn hash12(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// Part d'un pixel de taille `fw` centré en `p` couverte par le rectangle : bords lisses à toute distance.
fn couvre(p: vec2<f32>, bas: vec2<f32>, haut: vec2<f32>, fw: vec2<f32>) -> f32 {
    let l = max(fw, vec2<f32>(1.0e-4));
    let c = clamp((min(p + 0.5 * l, haut) - max(p - 0.5 * l, bas)) / l, vec2<f32>(0.0), vec2<f32>(1.0));
    return c.x * c.y;
}

struct Mur {
    albedo: vec3<f32>,
    normale: vec3<f32>,
    rugosite: f32,
    reflectance: f32,
    lueur: vec3<f32>,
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
    let ardoise = teinte.b > teinte.r;
    let couche = select(clamp(code, 0, 3), select(4, 5, ardoise), toit);
    let cote = COTES[couche];
    // Mur : (horizontale, −altitude) ; pan : (travers, descente). Dérivées prises en flot uniforme.
    let uv = select(vec2<f32>(travers, -world.y), vec2<f32>(travers, descente), toit) / cote;
    let gx = dpdx(uv);
    let gy = dpdy(uv);
    let c = textureSampleGrad(matieres_tex, matieres_smp, uv, couche, gx, gy).rgb;
    // La carte ne garde que x et y (BC5) ; z s'en déduit.
    let rxy = textureSampleGrad(reliefs_tex, matieres_smp, uv, couche, gx, gy).xy * 2.0 - 1.0;
    let r = vec3<f32>(rxy, sqrt(max(1.0 - dot(rxy, rxy), 0.0)));
    // Position sur la façade (m) : travées en `u`, étages en `v` (le rez-de-chaussée commence à v = 1).
    let facade = in.uv * TRAVEE;
    let fw = fwidth(facade);

    var flat = false;
    if mur > 0.5 || pitched > 0.0 {
        let haut3 = select(
            vec3<f32>(0.0, 1.0, 0.0),
            -normalize(vec3<f32>(n.x, -(n.x * n.x + n.z * n.z) / max(n.y, 0.3) - 1.0e-4, n.z)),
            toit,
        );
        let k_relief = tiles.tune.x * fade;
        let n_mat = normalize(t3 * r.x * k_relief + haut3 * r.y * k_relief + n * r.z);
        let albedo = teinte * c * GAINS[couche];
        pbr_input.N = n_mat;
        pbr_input.material.base_color = vec4<f32>(albedo, 1.0);
        pbr_input.material.perceptual_roughness = select(0.92, 0.55, couche == 5);
    } else {
        flat = true;
    }

    // ------------------------------------------------------------------------------------------------------ fenêtres
    let habitable = tiles.tune.w > 0.5 && mur > 0.5 && in.uv.y >= 1.0 && any(abs(in.uv - vec2<f32>(0.04)) > vec2<f32>(1.0e-3));
    if habitable {
        let p = vec2<f32>(fract(in.uv.x), fract(in.uv.y)) * TRAVEE;
        // Graine du bâtiment (sa teinte) et de la fenêtre.
        let bati = hash12(floor(teinte.rg * 251.0) + floor(teinte.b * 97.0));
        let baie = hash12(floor(in.uv) + bati * 61.0);
        let volets = couche != 3 && bati < 0.65;
        let loin = smoothstep(0.12, 0.55, max(fw.x, fw.y));
        let soleil = select(vec3<f32>(0.0, 1.0, 0.0), lights.directional_lights[0].direction_to_light, lights.n_directional_lights > 0u);
        let st = vec3<f32>(dot(soleil, t3), soleil.y, dot(soleil, n));
        // Déplacement sur la façade, par mètre de profondeur, d'un rayon qui remonte vers le soleil.
        let vers_soleil = st.xy / max(st.z, 0.12);
        let eclaire = st.z > 0.0 && soleil.y > 0.0;

        let v = normalize(view.world_position - world);
        let vt = vec3<f32>(dot(v, t3), v.y, dot(v, n));
        let glisse = -vt.xy / max(vt.z, 0.18);

        var col = pbr_input.material.base_color.rgb;
        var norm = pbr_input.N;
        var rug = pbr_input.material.perceptual_roughness;
        var refl = pbr_input.material.reflectance;
        var lueur = vec3<f32>(0.0);

        // Volets ouverts, à 5 cm devant le mur : lames et ombre portée.
        let vg = vec2<f32>(0.575, BAIE_BAS.y);
        let vd = vec2<f32>(BAIE_HAUT.x + 0.02, BAIE_BAS.y);
        let vt_taille = vec2<f32>(0.575, BAIE_HAUT.y - BAIE_BAS.y);
        var teintes_volets = array<vec3<f32>, 5>(
            vec3<f32>(0.16, 0.26, 0.20), vec3<f32>(0.16, 0.23, 0.32), vec3<f32>(0.20, 0.10, 0.05),
            vec3<f32>(0.22, 0.05, 0.05), vec3<f32>(0.66, 0.65, 0.60),
        );
        let teinte_volet = teintes_volets[u32(bati * 37.0) % 5u];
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
                let detail = 1.0 - smoothstep(0.012, 0.05, fw.y);
                col = mix(col, teinte_volet * mix(0.92, jour, detail), volet);
                norm = normalize(mix(norm, n, volet));
                rug = mix(rug, 0.6, volet);
            }
        }

        // Appui en saillie, et linteau de pierre sur la brique et la pierre.
        let appui_bas = vec2<f32>(BAIE_BAS.x - 0.09, BAIE_BAS.y - 0.08);
        let appui_haut = vec2<f32>(BAIE_HAUT.x + 0.09, BAIE_BAS.y);
        let appui = couvre(p, appui_bas, appui_haut, fw);
        if eclaire {
            let ombre_appui = couvre(p + vers_soleil * 0.07, appui_bas, appui_haut, fw + 0.02);
            col *= 1.0 - 0.45 * ombre_appui * (1.0 - appui);
        }
        col = mix(col, vec3<f32>(0.62, 0.58, 0.50), appui);
        if couche == 1 || couche == 2 {
            let linteau = couvre(p, vec2<f32>(BAIE_BAS.x - 0.09, BAIE_HAUT.y), vec2<f32>(BAIE_HAUT.x + 0.09, BAIE_HAUT.y + 0.17), fw);
            col = mix(col, vec3<f32>(0.60, 0.55, 0.44) * (0.92 + 0.16 * baie), linteau);
        }

        // Ouverture : on suit le regard jusqu'au fond du tableau (menuiserie et vitre) ou jusqu'à un de ses côtés.
        let trou = couvre(p, BAIE_BAS, BAIE_HAUT, fw);
        if trou > 0.0 {
            let dedans = clamp(p, BAIE_BAS, BAIE_HAUT);
            let fond = dedans + glisse * CREUX;
            var f = 1.0;
            var face = vec3<f32>(0.0);
            if fond.x < BAIE_BAS.x {
                f = (dedans.x - BAIE_BAS.x) / max(dedans.x - fond.x, 1.0e-4);
                face = t3;
            } else if fond.x > BAIE_HAUT.x {
                f = (BAIE_HAUT.x - dedans.x) / max(fond.x - dedans.x, 1.0e-4);
                face = -t3;
            }
            if fond.y < BAIE_BAS.y {
                let fy = (dedans.y - BAIE_BAS.y) / max(dedans.y - fond.y, 1.0e-4);
                if fy < f {
                    f = fy;
                    face = vec3<f32>(0.0, 1.0, 0.0);
                }
            } else if fond.y > BAIE_HAUT.y {
                let fy = (BAIE_HAUT.y - dedans.y) / max(fond.y - dedans.y, 1.0e-4);
                if fy < f {
                    f = fy;
                    face = vec3<f32>(0.0, -1.0, 0.0);
                }
            }
            let touche = mix(dedans, fond, f);
            let profondeur = CREUX * f;
            // Le soleil atteint ce point s'il repasse par l'ouverture.
            let ombre = select(1.0, mix(0.38, 1.0, couvre(touche + vers_soleil * profondeur, BAIE_BAS, BAIE_HAUT, vec2<f32>(0.03))), eclaire);
            var dans: vec3<f32>;
            var n_dans = n;
            var r_dans = 0.9;
            var refl_dans = pbr_input.material.reflectance;
            if dot(face, face) > 0.0 {
                // Tableau (côtés), dessus d'appui ou dessous de linteau.
                dans = select(teinte * 0.82, vec3<f32>(0.62, 0.58, 0.50), face.y > 0.5);
                if couche == 1 || couche == 2 {
                    dans = vec3<f32>(0.55, 0.50, 0.40) * select(0.85, 1.05, face.y > 0.5);
                }
                dans *= 1.0 - 0.25 * f;
                n_dans = face;
            } else {
                // Menuiserie : dormant, meneau et traverse ; derrière, la vitre.
                let q = touche - BAIE_BAS;
                let taille = BAIE_HAUT - BAIE_BAS;
                let bord = min(min(q.x, taille.x - q.x), min(q.y, taille.y - q.y));
                let cadre = max(
                    1.0 - smoothstep(0.055, 0.065, bord),
                    max(1.0 - smoothstep(0.022, 0.032, abs(q.x - 0.5 * taille.x)), 1.0 - smoothstep(0.016, 0.026, abs(q.y - 0.68 * taille.y))),
                );
                let bois = select(vec3<f32>(0.70, 0.69, 0.65), vec3<f32>(0.20, 0.11, 0.05), fract(bati * 13.7) > 0.75);
                // Rideaux tirés d'un côté ou de l'autre, propres à chaque fenêtre.
                let ouvert = 0.15 + 0.5 * fract(baie * 7.3);
                let x = q.x / taille.x;
                let rideau = select(0.0, 1.0, (x < ouvert * step(0.35, baie)) || (x > 1.0 - ouvert * step(baie, 0.7)));
                let pli = 0.8 + 0.2 * sin(x * 70.0 + baie * 9.0);
                let interieur = mix(
                    vec3<f32>(0.012, 0.014, 0.018),
                    vec3<f32>(0.20, 0.18, 0.15) * pli,
                    rideau * 0.85,
                );
                dans = mix(interieur, bois, cadre);
                r_dans = mix(0.04, 0.55, cadre);
                refl_dans = mix(vec3<f32>(0.75), pbr_input.material.reflectance, cadre);
                // La nuit, certaines pièces sont allumées.
                if soleil.y < 0.03 && baie > 0.55 {
                    lueur = vec3<f32>(0.55, 0.36, 0.14) * (1.0 - cadre) * (0.4 + 0.6 * rideau);
                }
            }
            col = mix(col, dans * ombre, trou);
            norm = normalize(mix(norm, n_dans, trou));
            rug = mix(rug, r_dans, trou);
            refl = mix(refl, refl_dans, trou);
            lueur *= trou;
        }

        // Au loin : la moyenne du mur et de ses percements.
        let part = 0.14 + select(0.0, 0.12, volets);
        let fond_loin = mix(pbr_input.material.base_color.rgb, select(vec3<f32>(0.03), mix(vec3<f32>(0.03), teinte_volet, 0.46), volets), part);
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
    let pixel_m = max(length(dpdx(world)), length(dpdy(world)));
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
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
