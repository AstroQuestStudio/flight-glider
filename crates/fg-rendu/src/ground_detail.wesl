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
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> detail: Detail;

// Textures libres (CC0, ambientCG) projetées dans le monde sur le plan (est, nord) : herbe, terre et sous-bois, asphalte. On ne
// module que la LUMINOSITÉ de la photo, normalisée par la luminosité linéaire moyenne de la texture (mesurée sur le fichier) ; le
// poids de chaque matière est celui de la classe de sol déjà estimée d'après la couleur. Tailles réelles : NON VÉRIFIÉES.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var grass_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var tex_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var soil_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var paved_tex: texture_2d<f32>;
// Normales (OpenGL, linéaires) : le sol est cuit (sans éclairage par pixel), on s'en sert pour un ombrage de relief avec la direction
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
const RELIEF_TEX_K: f32 = 0.9;
const GRASS_TEX_M: f32 = 1.5;
const SOIL_TEX_M: f32 = 2.0;
const PAVED_TEX_M: f32 = 2.0;
const GRASS_MEAN: f32 = 0.1454;
const SOIL_MEAN: f32 = 0.3022;
const PAVED_MEAN: f32 = 0.1977;
const TEX_GAIN: f32 = 0.8;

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
    // Échantillons des textures libres, en flot uniforme (les dérivées l'exigent), appliqués plus bas selon la classe de sol.
    let p_t = vec2<f32>(world.x + detail.origin.x, -world.z + detail.origin.y);
    let uv_g = p_t / GRASS_TEX_M;
    let uv_s = p_t / SOIL_TEX_M;
    let uv_p = p_t / PAVED_TEX_M;
    let lum_w = vec3<f32>(0.2126, 0.7152, 0.0722);
    let l_grass = dot(textureSampleGrad(grass_tex, tex_smp, uv_g, dpdx(uv_g), dpdy(uv_g)).rgb, lum_w);
    let l_soil = dot(textureSampleGrad(soil_tex, tex_smp, uv_s, dpdx(uv_s), dpdy(uv_s)).rgb, lum_w);
    let l_paved = dot(textureSampleGrad(paved_tex, tex_smp, uv_p, dpdx(uv_p), dpdy(uv_p)).rgb, lum_w);
    let ng = textureSampleGrad(grass_nrm, tex_smp, uv_g, dpdx(uv_g), dpdy(uv_g)).xyz * 2.0 - 1.0;
    let ns = textureSampleGrad(soil_nrm, tex_smp, uv_s, dpdx(uv_s), dpdy(uv_s)).xyz * 2.0 - 1.0;
    let np = textureSampleGrad(paved_nrm, tex_smp, uv_p, dpdx(uv_p), dpdy(uv_p)).xyz * 2.0 - 1.0;
    // Photo à 25 cm autour du terrain : on n'en garde que le détail (rapport à elle-même deux niveaux plus floue, soit
    // la finesse de la photo du morceau), pour garder ses couleurs et ses ombres. L'écart s'annule de lui-même au loin.
    let uv_f = (world.xz - detail.fin.xy) * detail.fin.z + vec2<f32>(0.5);
    let net = textureSample(fine_tex, tex_smp, uv_f).rgb;
    let flou = textureSampleBias(fine_tex, tex_smp, uv_f, 2.0).rgb;
    let bord = max(abs(uv_f.x - 0.5), abs(uv_f.y - 0.5));
    var w_fin = detail.fin.w * (1.0 - smoothstep(0.40, 0.49, bord));
    for (var k = 0; k < 8; k = k + 1) {
        let g = detail.gommes[k];
        if g.z > 0.0 {
            w_fin *= smoothstep(g.z * 0.75, g.z, distance(world.xz, g.xy));
        }
    }
    let ecart = clamp(net / max(flou, vec3<f32>(0.01)), vec3<f32>(0.5), vec3<f32>(1.8));
    rgb *= mix(vec3<f32>(1.0), ecart, w_fin);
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
        let w_green = mix(smoothstep(0.0, 0.04 * max(lum * 4.0, 0.2), green), 1.0, tondu);
        let w_grey = (1.0 - smoothstep(0.05, 0.16, sat)) * (1.0 - tondu);
        let w_bare = (1.0 - w_green) * (1.0 - w_grey);
        let w_dark = 1.0 - smoothstep(0.015, 0.06, lum);

        // Seules les classes présentes sont calculées (les classes de sol sont groupées dans l'espace : les branches
        // restent cohérentes d'un pixel à l'autre, et le coût tombe à celui d'une ou deux classes au lieu de quatre).
        var m = 0.0;

        // Herbe et cultures : brins fins, ondulations, et sillons orientés par parcelle de 80 m.
        if w_green > 0.01 {
            let blades = fbm(p, 6.0, 3, fw);
            let swell = fbm(p, 0.35, 2, fw);
            let cell = floor(p / 80.0);
            let ang = hash12(cell) * 3.14159;
            let dir = vec2<f32>(cos(ang), sin(ang));
            let rows_on = step(0.45, hash12(cell + vec2<f32>(17.0, 3.0)));
            let rows_w = clamp(1.0 - fw * 2.5, 0.0, 1.0);
            let rows = sin(dot(p, dir) * 8.37758) * rows_on * rows_w * (1.0 - plateforme);
            m += w_green * (0.20 * blades + 0.14 * swell + 0.07 * rows);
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

        // Textures libres : moyenne des rapports de luminosité des matières présentes, pondérée par leur classe de sol.
        if detail.extra.x > 0.0 {
            let r_grass = clamp(1.0 + TEX_GAIN * (l_grass / GRASS_MEAN - 1.0), 0.4, 2.2);
            let r_soil = clamp(1.0 + TEX_GAIN * (l_soil / SOIL_MEAN - 1.0), 0.4, 2.2);
            let r_paved = clamp(1.0 + TEX_GAIN * (l_paved / PAVED_MEAN - 1.0), 0.4, 2.2);
            let wg = w_green * detail.extra.y;
            let wb = w_bare * detail.extra.z;
            let wp = w_grey * detail.extra.w;
            let wsum = wg + wb + wp;
            if wsum > 0.001 {
                let r = (wg * r_grass + wb * r_soil + wp * r_paved) / wsum;
                rgb = rgb * mix(1.0, r, detail.extra.x * fade * min(wsum, 1.0));

                // Ombrage de relief par les normales : éclairement de la normale perturbée moins celui du sol plat, rapporté à ce
                // dernier. `detail.sun.xy` a pour longueur 1 − sin(hauteur) (nulle au zénith et sous l'horizon : rien alors).
                let sl = length(detail.sun.xy);
                if sl > 1.0e-4 {
                    let sin_h = clamp(1.0 - sl, 0.0, 1.0);
                    let sd = vec3<f32>(detail.sun.xy / sl * sqrt(1.0 - sin_h * sin_h), sin_h);
                    // Normale (x est, y « haut de l'image » = sud, z haut) → (est, nord, haut) : y change de signe.
                    let tn = (wg * normalize(vec3<f32>(ng.x, -ng.y, ng.z)) + wb * normalize(vec3<f32>(ns.x, -ns.y, ns.z)) + wp * normalize(vec3<f32>(np.x, -np.y, np.z))) / wsum;
                    let rel = (dot(normalize(tn), sd) - sin_h) / max(sin_h, 0.3);
                    rgb = rgb * (1.0 + RELIEF_TEX_K * detail.extra.x * fade * min(wsum, 1.0) * clamp(rel, -0.6, 0.6));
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

    // Détail rocheux triplanaire sur pentes fortes (falaises alpines / crêtes) : échantillonné en flot uniforme.
    let p_rock = detail.origin.xy + vec2<f32>(world.x, -world.z);
    let tri_n = abs(in.world_normal);
    let tri_p = pow(tri_n, vec3<f32>(4.0));
    let tri_w = tri_p / max(tri_p.x + tri_p.y + tri_p.z, 1e-4);
    let r_xy = textureSample(rock_tex, tex_smp, vec2<f32>(p_rock.x, world.y) * 0.038).rgb;
    let r_zy = textureSample(rock_tex, tex_smp, vec2<f32>(p_rock.y, world.y) * 0.038).rgb;
    let r_xz = textureSample(rock_tex, tex_smp, p_rock * 0.038).rgb;
    let rock_tex_col = r_xy * tri_w.z + r_zy * tri_w.x + r_xz * tri_w.y;
    let snow_tex_col = textureSample(snow_tex, tex_smp, p_rock * 0.025).rgb;

    let slope_rock = smoothstep(0.84, 0.56, abs(in.world_normal.y)) * (1.0 - smoothstep(6000.0, 22000.0, dist));
    if slope_rock > 0.01 {
        let strata = vnoise(vec2<f32>(p_t.x * 0.08 + p_t.y * 0.05, world.y * 0.28));
        let crags = vnoise(vec2<f32>(p_t.x * 0.35 - p_t.y * 0.22, world.y * 0.65));
        let proc_rock = mix(vec3<f32>(0.18, 0.19, 0.21), vec3<f32>(0.36, 0.35, 0.33), strata) * (0.72 + 0.56 * crags);
        let rock_mod = select(proc_rock, mix(proc_rock, rock_tex_col, 0.72), detail.alpine.x > 0.5);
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
            let snow_col = select(proc_snow, mix(proc_snow, snow_tex_col * 1.05, 0.65), detail.alpine.y > 0.5);
            rgb = mix(rgb, snow_col, snow_w);
        }
    }

    // Contraste organique moyenne altitude (300 m - 4 km) : évite les aplats dans les plaines et forêts.
    let mid_fade = (1.0 - smoothstep(1800.0, 5500.0, dist)) * smoothstep(80.0, 350.0, dist);
    if mid_fade > 0.01 {
        let macro_n = vnoise(p_t * 0.028) - 0.5;
        rgb = rgb * (1.0 + 0.10 * mid_fade * macro_n);
    }

    // Ombres portées des nuages, là où le soleil les place.
    rgb = rgb * ombre_nuages(world.xyz, detail.cloud);

    pbr_input.material.base_color = vec4<f32>(rgb, pbr_input.material.base_color.a);
    var out: FragmentOutput;
    // Sol cuit (par défaut) : sans éclairage par pixel ; avec `--sol-pbr`, éclairage complet.
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
        // Le sol est cuit, mais les hangars, les arbres et le planeur doivent y poser leur ombre : on lit la carte d'ombres
        // du soleil, sans le reste de l'éclairage.
        if lights.n_directional_lights > 0u
            && (lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            let view_z = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z,
                view.view_from_world[3].z), in.world_position);
            let au_soleil = fetch_directional_shadow(0u, in.world_position, in.world_normal, view_z, in.position.xy);
            // Une ombre reste éclairée par le ciel : plus sombre et plus bleue, jamais noire.
            out.color = vec4<f32>(out.color.rgb * mix(vec3<f32>(0.50, 0.56, 0.68), vec3<f32>(1.0), au_soleil), out.color.a);
        }
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
