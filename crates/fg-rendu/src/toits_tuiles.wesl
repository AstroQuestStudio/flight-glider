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
    // x : force (0 = coupé), y : distance (m) où le motif commence à s'effacer, z : distance où il a disparu, w : réservé.
    tune: vec4<f32>,
    // xy : origine de rendu en repère local (m, est puis nord), ramenée modulo 8192 ; zw : réservé.
    origin: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> tiles: Tiles;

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
