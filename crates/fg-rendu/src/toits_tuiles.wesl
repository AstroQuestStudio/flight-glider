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
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> tiles: Tiles;

// Textures libres (CC0, ambientCG) : enduit des murs et ardoise des toits, projetées dans le monde. On ne module que la
// LUMINOSITÉ de la teinte déjà choisie (palette des bâtiments), normalisée par la luminosité linéaire moyenne de la texture.
// Tailles réelles des textures, gains et moyennes (mesurées sur les fichiers) : NON VÉRIFIÉES pour les tailles.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var wall_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var wall_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var roof_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var roof_smp: sampler;
const WALL_TEX_M: f32 = 2.0;    // largeur (m) couverte par une répétition de l'enduit (hypothèse)
const ROOF_TEX_M: f32 = 2.5;    // largeur (m) couverte par une répétition de l'ardoise (hypothèse)
const WALL_MEAN: f32 = 0.5250;  // luminosité linéaire moyenne de l'enduit
const ROOF_MEAN: f32 = 0.0269;  // luminosité linéaire moyenne de l'ardoise
const WALL_GAIN: f32 = 3.0;     // l'enduit varie de 3,8 % seulement : gain pour le rendre lisible
const ROOF_GAIN: f32 = 1.0;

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
    let wall_lum = dot(wall_c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let roof_lum = dot(roof_c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let wall_w = 1.0 - smoothstep(0.25, 0.45, n.y);
    let tex_k = tiles.tune.w * fade;
    var detail_mul = 1.0;
    if tex_k > 0.0 {
        let wr = clamp(1.0 + WALL_GAIN * (wall_lum / WALL_MEAN - 1.0), 0.5, 2.0);
        let rr = clamp(1.0 + ROOF_GAIN * (roof_lum / ROOF_MEAN - 1.0), 0.4, 2.5);
        detail_mul = mix(1.0, wr, tex_k * wall_w * tiles.origin.z) * mix(1.0, rr, tex_k * pitched * tiles.origin.w);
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
