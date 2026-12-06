// Tuiles des toits en pente : rangées qui se recouvrent (ombre sous le bord de chaque rangée), joints verticaux décalés d'une
// demi-tuile d'une rangée à l'autre, légère variation de ton par tuile. Calculé par shader à partir de la position dans le
// monde et de la normale (le pan est reconnu à sa pente : ni les murs, ni les toits plats), sans texture. Le motif s'efface
// avec la distance et quand une tuile approche la taille d'un pixel (retour à la teinte moyenne : pas de scintillement).
// Les constantes sont celles de `toits_tuiles.rs::tests` (testées).
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT;
import bevy_pbr::render::mesh_view_bindings::view;

struct Tiles {
    // x : force (0 = coupé), y : distance (m) où le motif commence à s'effacer, z : distance où il a disparu, w : force du détail
    // des textures libres de mur et de toit (0 = coupé).
    tune: vec4<f32>,
    // xy : origine de rendu en repère local (m, est puis nord), ramenée modulo 8192 ; z : 1 si la texture de mur est présente ;
    // w : 1 si celle de toit est présente (une texture absente est remplacée par du blanc : il ne faut pas s'en servir).
    origin: vec4<f32>,
    // Moyennes mesurées au chargement : x luminosité linéaire du mur, y du toit, z rugosité du mur, w du toit.
    means: vec4<f32>,
    // x gain du détail de luminosité du mur, y du toit.
    gains: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> tiles: Tiles;

// Textures libres (CC0, ambientCG) : enduit des murs et ardoise des toits, projetées dans le monde. On ne module que la
// LUMINOSITÉ de la teinte déjà choisie (palette des bâtiments), normalisée par la luminosité linéaire moyenne de la texture.
// Tailles réelles des textures, gains et moyennes (mesurées sur les fichiers) : NON VÉRIFIÉES pour les tailles.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var wall_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var wall_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var roof_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var roof_smp: sampler;
// Normales (OpenGL : vert vers le haut de l'image) et rugosités, linéaires ; elles partagent le sampler de la couleur.
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var wall_nrm: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var wall_rgh: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var roof_nrm: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var roof_rgh: texture_2d<f32>;
const WALL_TEX_M: f32 = 2.0;    // largeur (m) couverte par une répétition de l'enduit (hypothèse)
const ROOF_TEX_M: f32 = 2.5;    // largeur (m) couverte par une répétition de l'ardoise (hypothèse)

const ROW_H: f32 = 0.34;   // longueur visible d'une rangée, mesurée le long du pan (m)
const TILE_W: f32 = 0.26;  // largeur d'une tuile (m)
const MEAN: f32 = 0.90;    // facteur moyen du motif (teinte vers laquelle on s'efface)

fn hash12(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let world = in.world_position.xyz;
    let dist = distance(world, view.world_position);
    // Taille d'un pixel sur le pan (m), mesurée AVANT tout branchement : les dérivées ne sont valables qu'en flot uniforme.
    let pixel_m = max(length(dpdx(world)), length(dpdy(world)));
    let fade = 1.0 - smoothstep(tiles.tune.y, tiles.tune.z, dist);
    let n = normalize(pbr_input.N);
    // Pan incliné : pente (cosinus de l'inclinaison) entre 0,5 et 0,96 ; murs (≈ 0) et toits plats (≈ 1) exclus.
    let pitched = smoothstep(0.50, 0.60, n.y) * (1.0 - smoothstep(0.955, 0.985, n.y));
    // Textures libres : coordonnées et échantillons calculés ICI, en flot uniforme (les dérivées l'exigent), appliqués plus bas.
    // Mur : horizontale le long de la face × altitude ; toit : le long du pan et en travers (comme les tuiles).
    let p_all = vec2<f32>(world.x + tiles.origin.x, -world.z + tiles.origin.y);
    let hn = normalize(vec2<f32>(n.x, -n.z) + vec2<f32>(1.0e-6, 0.0));
    let wall_uv = vec2<f32>(dot(p_all, vec2<f32>(-hn.y, hn.x)), world.y) / WALL_TEX_M;
    let roof_uv = vec2<f32>(dot(p_all, vec2<f32>(-hn.y, hn.x)), dot(p_all, hn) / max(n.y, 0.3)) / ROOF_TEX_M;
    let wall_c = textureSampleGrad(wall_tex, wall_smp, wall_uv, dpdx(wall_uv), dpdy(wall_uv)).rgb;
    let roof_c = textureSampleGrad(roof_tex, roof_smp, roof_uv, dpdx(roof_uv), dpdy(roof_uv)).rgb;
    // Normales : repère tangent analytique. Mur : T = horizontale le long de la face, « vers le haut de l'image » = vers le bas du
    // monde (v croît avec l'altitude). Toit : T = horizontale en travers du pan, « vers le haut de l'image » = vers le faîtage.
    let wall_t = vec3<f32>(-hn.y, 0.0, -hn.x);
    // Un toit plat a n.x = n.z = 0 : sans le petit terme vertical, ce vecteur est nul, sa normalisation donne NaN, et le NaN
    // (NaN × 0 = NaN) contaminait la normale de tous les toits plats proches (noirs avant le 06/12/2026).
    let roof_d = normalize(vec3<f32>(n.x, -(n.x * n.x + n.z * n.z) / max(n.y, 0.3) - 1.0e-4, n.z));
    let wn = textureSampleGrad(wall_nrm, wall_smp, wall_uv, dpdx(wall_uv), dpdy(wall_uv)).xyz * 2.0 - 1.0;
    let rn = textureSampleGrad(roof_nrm, roof_smp, roof_uv, dpdx(roof_uv), dpdy(roof_uv)).xyz * 2.0 - 1.0;
    let n_wall = normalize(wall_t * wn.x - vec3<f32>(0.0, 1.0, 0.0) * wn.y + n * wn.z);
    let n_roof = normalize(wall_t * rn.x - roof_d * rn.y + n * rn.z);
    let wall_r = textureSampleGrad(wall_rgh, wall_smp, wall_uv, dpdx(wall_uv), dpdy(wall_uv)).r;
    let roof_r = textureSampleGrad(roof_rgh, roof_smp, roof_uv, dpdx(roof_uv), dpdy(roof_uv)).r;
    let wall_lum = dot(wall_c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let roof_lum = dot(roof_c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let wall_w = 1.0 - smoothstep(0.25, 0.45, n.y);
    let tex_k = tiles.tune.w * fade;
    var detail_mul = 1.0;
    if tex_k > 0.0 {
        let wr = clamp(1.0 + tiles.gains.x * (wall_lum / max(tiles.means.x, 1.0e-4) - 1.0), 0.5, 2.0);
        let rr = clamp(1.0 + tiles.gains.y * (roof_lum / max(tiles.means.y, 1.0e-4) - 1.0), 0.4, 2.5);
        let kw = tex_k * wall_w * tiles.origin.z;
        let kr = tex_k * pitched * tiles.origin.w;
        detail_mul = mix(1.0, wr, kw) * mix(1.0, rr, kr);
        // Normale perturbée (les deux matières se combinent par leurs écarts à la normale géométrique) et rugosité : la rugosité de
        // base est conservée en moyenne et ne varie qu'autour de sa valeur.
        pbr_input.N = normalize(n + (n_wall - n) * kw + (n_roof - n) * kr);
        let rough_base = pbr_input.material.perceptual_roughness;
        let d_rough = (wall_r - tiles.means.z) * kw + (roof_r - tiles.means.w) * kr;
        pbr_input.material.perceptual_roughness = clamp(rough_base + d_rough, 0.25, 1.0);
    }
    // Vitres des façades : reflet spéculaire de ciel + légère profondeur intérieure chaude sur certaines fenêtres.
    let bc = pbr_input.material.base_color.rgb;
    let bc_lum = dot(bc, vec3<f32>(0.2126, 0.7152, 0.0722));
    let is_glass = wall_w * (1.0 - smoothstep(0.04, 0.14, bc_lum)) * step(bc.r + 0.01, bc.b);
    if is_glass > 0.1 {
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.06, is_glass);
        pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3<f32>(0.92), is_glass);
        pbr_input.N = n;
        let win_cell = floor(vec2<f32>((world.x + tiles.origin.x) * 0.45, world.y * 0.35));
        let warm_win = step(0.68, hash12(win_cell)) * is_glass;
        pbr_input.material.emissive = vec4<f32>(
            pbr_input.material.emissive.rgb + vec3<f32>(0.22, 0.14, 0.05) * warm_win,
            pbr_input.material.emissive.a,
        );
    }
    // Micro-patine des façades (légère variation d'enduit et assombrissement vertical).
    if wall_w > 0.05 && fade > 0.0 {
        let p_wall = vec2<f32>(world.x + tiles.origin.x - world.z + tiles.origin.y, world.y);
        let grain = 0.94 + 0.12 * hash12(floor(p_wall * 1.4));
        detail_mul *= mix(1.0, grain, wall_w * fade * 0.45);
    }
    // Toits plats industriels et hangars : gravillons PBR, joints de membrane/bac acier (4 × 8 m) et lanterneaux discrets.
    let flat_w = smoothstep(0.955, 0.985, n.y);
    if flat_w > 0.01 && fade > 0.0 {
        let gravel = 0.88 + 0.24 * hash12(floor(p_all * 5.5));
        let seam_u = fract(p_all.x / 4.0);
        let seam_v = fract(p_all.y / 8.0);
        let seam = mix(0.84, 1.0, smoothstep(0.0, 0.035, min(min(seam_u, 1.0 - seam_u), min(seam_v, 1.0 - seam_v))));
        let panel_var = 0.95 + 0.10 * hash12(floor(vec2<f32>(p_all.x / 4.0, p_all.y / 8.0)));
        let flat_detail = gravel * seam * panel_var;
        let flat_k = flat_w * fade * clamp(1.0 - smoothstep(0.35, 1.0, pixel_m), 0.25, 1.0);
        detail_mul *= mix(1.0, flat_detail, flat_k * 0.85);
        pbr_input.material.perceptual_roughness = mix(
            pbr_input.material.perceptual_roughness,
            0.84 + 0.08 * hash12(floor(p_all * 2.0)),
            flat_w,
        );
    }
    pbr_input.material.base_color = vec4<f32>(
        pbr_input.material.base_color.rgb * detail_mul,
        pbr_input.material.base_color.a,
    );
    if tiles.tune.x > 0.0 && fade > 0.0 && pitched > 0.0 {
        // Repère local (est, nord) ; la descente du pan est la composante horizontale de la normale.
        let p = vec2<f32>(world.x + tiles.origin.x, -world.z + tiles.origin.y);
        let down = normalize(vec2<f32>(n.x, -n.z) + vec2<f32>(1.0e-6, 0.0));
        let side = vec2<f32>(-down.y, down.x);
        let v = dot(p, down) / max(n.y, 0.3) / ROW_H;
        let row = floor(v);
        let u = dot(p, side) / TILE_W + 0.5 * row;
        let fv = fract(v);
        let fu = fract(u);
        // Ombre sous le bord de la rangée (0,72 au bord, 1 à 25 % de la rangée), joint vertical (0,85), variation 0,93–1,07.
        let shade_row = mix(0.72, 1.0, smoothstep(0.0, 0.25, fv));
        let joint = mix(0.85, 1.0, smoothstep(0.0, 0.06, min(fu, 1.0 - fu)));
        let tone = 0.93 + 0.14 * hash12(vec2<f32>(floor(u), row));
        let detail = shade_row * joint * tone;
        // Extinction quand une tuile fait moins d'environ un pixel et quand le pan est loin.
        // Un pixel couvre `pixel_m` mètres : en tuiles, il vaut pixel_m / (plus petite dimension d'une tuile).
        let px = pixel_m / min(TILE_W, ROW_H * max(n.y, 0.3));
        // Plein effet jusqu'à ≈ 2,5 pixels par tuile, éteint (teinte moyenne) à ≈ 1 pixel par tuile.
        let smear = 1.0 - smoothstep(0.4, 0.9, px);
        let k = tiles.tune.x * fade * smear * pitched;
        let factor = mix(1.0, detail / MEAN, k);
        pbr_input.material.base_color = vec4<f32>(
            pbr_input.material.base_color.rgb * factor,
            pbr_input.material.base_color.a,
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
