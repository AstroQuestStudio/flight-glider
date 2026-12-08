//! Intégration des froxels en passe de calcul (Veystralis M-20c).
//!
//! Un fil par colonne (x, y) de la grille parcourt les tranches de la plus proche à la plus lointaine et écrit,
//! pour chaque tranche j, la lumière accumulée L et la transmittance T à la frontière j+1. Coût O(Z) lectures par
//! colonne, contre O(Z²) pour l'ancienne passe plein écran (chaque pixel de l'atlas refaisait la somme).
//!
//! Les structures doivent rester identiques à celles de volumetric_froxel.wesl et de `FroxelUniform` (froxel.rs).

struct FogVol {
    local_from_world: mat4x4<f32>,
    color: vec4<f32>,
    p0: vec4<f32>,
    up_ground: vec4<f32>,
    center_dust: vec4<f32>,
    dust: vec4<f32>,
}

struct Froxel {
    prev_clip_from_world: mat4x4<f32>,
    ambient: vec4<f32>,
    jitter: vec4<f32>,
    gains: vec4<f32>,
    // nombre de volumes, proche, lointain, historique valide (0/1)
    params1: vec4<f32>,
    // tranches x, y, z ; tuiles de l'atlas en largeur
    grid: vec4<f32>,
    opts: vec4<f32>,
    view_from_clip: mat4x4<f32>,
    volumes: array<FogVol, 8>,
}

@group(0) @binding(0) var<uniform> froxel: Froxel;
@group(0) @binding(1) var inj_tex: texture_2d<f32>;
@group(0) @binding(2) var integ_out: texture_storage_2d<rgba16float, write>;

fn froxel_depth(i: f32) -> f32 {
    let near = froxel.params1.y;
    let far = froxel.params1.z;
    return near * pow(far / near, i / froxel.grid.z);
}

fn view_point(ndc: vec2<f32>, z: f32) -> vec3<f32> {
    let p = froxel.view_from_clip * vec4<f32>(ndc, z, 1.0);
    return p.xyz / p.w;
}

@compute @workgroup_size(8, 8, 1)
fn integrate(@builtin(global_invocation_id) id: vec3<u32>) {
    let g = vec3<u32>(froxel.grid.xyz);
    if (id.x >= g.x || id.y >= g.y) {
        return;
    }
    let tiles = u32(froxel.grid.w);
    // Rayon du centre de la colonne (même convention que `view_ray` de la passe d'injection).
    let uv = (vec2<f32>(id.xy) + 0.5) / froxel.grid.xy;
    let ndc = uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let ro = view_point(ndc, 1.0);
    let rd = normalize(view_point(ndc, 0.5) - ro);
    let inv_cos_z = 1.0 / max(-rd.z, 1e-3);

    var L = vec3<f32>(0.0);
    var T = 1.0;
    var d0 = froxel_depth(0.0);
    for (var j = 0u; j < g.z; j += 1u) {
        let px = vec2<i32>(vec2<u32>(j % tiles, j / tiles) * g.xy + id.xy);
        let s = textureLoad(inj_tex, px, 0);
        let d1 = froxel_depth(f32(j + 1u));
        let Tj = exp(-s.a * (d1 - d0) * inv_cos_z);
        L += T * (s.rgb - s.rgb * Tj) / max(s.a, 1e-5);
        T *= Tj;
        textureStore(integ_out, px, vec4<f32>(L, T));
        d0 = d1;
    }
}
