//! Brouillard volumétrique à froxels (Veystralis M-20), façon Unreal / Frostbite.
//!
//! Trois passes dans un atlas 2D (8 tuiles de large, une tuile par tranche de profondeur exponentielle ;
//! grille réglable, 160x90x64 par défaut) :
//!   A. `inject`    : lumière diffusée S et extinction sigma_t de chaque froxel (directionnelles à
//!                    ombres, TOUTES les lumières locales des clusters, ambiant, densité de la
//!                    boîte + décroissance en hauteur), réutilisation temporelle par reprojection ;
//!   B. `integrate` : passe de calcul (volumetric_froxel_integrate.wesl, M-20c), un fil par colonne ;
//!   C. `compose`   : lecture à la profondeur de chaque pixel, fusion sur l'image (L + fond * T).

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import package::render::mesh_view_bindings::{globals, lights, view, clustered_lights};
import package::render::mesh_view_types::{
    DIRECTIONAL_LIGHT_FLAGS_VOLUMETRIC_BIT,
    POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE,
};
import package::render::shadow_sampling::{
    sample_shadow_map_hardware,
    sample_shadow_cubemap,
    sample_shadow_map,
    SPOT_SHADOW_TEXEL_SIZE
};
import package::render::shadows::{get_cascade_index, world_to_directional_light_local};
import package::render::view_transformations::{
    direction_view_to_world,
    frag_coord_to_ndc,
    frag_coord_to_uv,
    ndc_to_uv,
    position_ndc_to_view,
    position_view_to_world,
    uv_to_ndc
};
import bevy_render::maths::orthonormalize;
import package::render::clustered_forward as clustering;
import package::render::pbr_lighting::getDistanceAttenuation;

// Doit rester identique aux constantes de froxel.rs.
const LOC_REF: f32 = 700.0;
const LOC_COMP: f32 = 0.4;
// M-42 : halos des lampes ponctuelles. Rayon de lissage de la source (m, au carré) et plafond de la contribution d'UNE lumière
// (avant gain) : sans eux, 1/d² au ras d'une lampe dessine une grosse boule blanche (écrans du hangar, hublot de la cantine).
const LOC_R0_SQ: f32 = 1.0;
const LOC_CAP: f32 = 160.0;
const FRAC_4_PI: f32 = 0.07957747154594767;

const MAX_VOLUMES: u32 = 8u;

// Un FogVolume (boîte orientée) : densité, couleur, phase, hauteur, poussière.
struct FogVol {
    local_from_world: mat4x4<f32>,
    // rgb = couleur du brouillard * teinte de lumière * intensité lumineuse ; w = densité
    color: vec4<f32>,
    // diffusion, absorption, asymétrie, décroissance en hauteur
    p0: vec4<f32>,
    // xyz = haut (normalisé) ; w = hauteur du sol (m le long du haut, depuis le centre)
    up_ground: vec4<f32>,
    // xyz = centre monde ; w = amplitude de la poussière
    center_dust: vec4<f32>,
    // fréquence de la poussière (1/m), vitesse de dérive (m/s), -, -
    dust: vec4<f32>,
}

struct Froxel {
    prev_clip_from_world: mat4x4<f32>,
    // rgb = couleur ambiante * intensité
    ambient: vec4<f32>,
    // xyz = jitter de Halton ; w = poids de l'historique
    jitter: vec4<f32>,
    // gain des lumières locales, gain des directionnelles, asymétrie du lobe avant local, poids du lobe avant
    gains: vec4<f32>,
    // nombre de volumes, proche, lointain, historique valide (0/1)
    params1: vec4<f32>,
    // M-20c : tranches x, y, z de la grille ; tuiles de l'atlas en largeur (grille réglable par palier de qualité)
    grid: vec4<f32>,
    // ombres des lumières locales (0/1), poussière (0/1), -, -
    opts: vec4<f32>,
    // vue <- clip (utilisée par la passe de calcul d'intégration)
    view_from_clip: mat4x4<f32>,
    volumes: array<FogVol, 8>,
}

// Taille de l'atlas en pixels : (x * tuiles, y * tranches / tuiles).
fn atlas_size() -> vec2<f32> {
    return vec2<f32>(froxel.grid.x * froxel.grid.w, froxel.grid.y * (froxel.grid.z / froxel.grid.w));
}

@group(1) @binding(0) var<uniform> froxel: Froxel;
@group(1) @binding(1) var hist_tex: texture_2d<f32>;
@group(1) @binding(2) var hist_sampler: sampler;
@group(1) @binding(4) var integ_tex: texture_2d<f32>;
@group(1) @binding(5) var integ_sampler: sampler;
@if(MULTISAMPLED)
@group(1) @binding(6) var depth_tex: texture_depth_multisampled_2d;
@else
@group(1) @binding(6) var depth_tex: texture_depth_2d;

// Profondeur de la frontière i (0..=64), échelle exponentielle.
fn froxel_depth(i: f32) -> f32 {
    let near = froxel.params1.y;
    let far = froxel.params1.z;
    return near * pow(far / near, i / froxel.grid.z);
}

// Pixel de l'atlas -> (cellule x, cellule y, tranche).
fn cell_slice(p: vec2<f32>) -> vec3<u32> {
    let px = vec2<u32>(p);
    let tile = vec2<u32>(px.x / u32(froxel.grid.x), px.y / u32(froxel.grid.y));
    return vec3<u32>(px.x % u32(froxel.grid.x), px.y % u32(froxel.grid.y), tile.y * u32(froxel.grid.w) + tile.x);
}

fn atlas_px(cell: vec2<u32>, slice: u32) -> vec2<i32> {
    let tile = vec2<u32>(slice % u32(froxel.grid.w), slice / u32(froxel.grid.w));
    return vec2<i32>(tile * vec2<u32>(u32(froxel.grid.x), u32(froxel.grid.y)) + cell);
}

// Échantillon bilinéaire dans une tranche : uv de l'image (0..1), coordonnée contenue dans la tuile.
fn atlas_uv(uv: vec2<f32>, slice: i32) -> vec2<f32> {
    let tile = vec2<f32>(f32(slice % i32(froxel.grid.w)), f32(slice / i32(froxel.grid.w)));
    let px = clamp(uv * froxel.grid.xy, vec2<f32>(0.5), froxel.grid.xy - vec2<f32>(0.5));
    return (tile * froxel.grid.xy + px) / atlas_size();
}

fn hist_slice(uv: vec2<f32>, slice: i32) -> vec4<f32> {
    let s = clamp(slice, 0, i32(froxel.grid.z) - 1);
    return textureSampleLevel(hist_tex, hist_sampler, atlas_uv(uv, s), 0.0);
}

fn integ_slice(uv: vec2<f32>, slice: i32) -> vec4<f32> {
    let s = clamp(slice, 0, i32(froxel.grid.z) - 1);
    return textureSampleLevel(integ_tex, integ_sampler, atlas_uv(uv, s), 0.0);
}

fn henyey_greenstein(g: f32, neg_LdotV: f32) -> f32 {
    let denom = 1.0 + g * g - 2.0 * g * neg_LdotV;
    return (1.0 - g * g) / (denom * sqrt(denom));
}

fn hash13(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

// Bruit de valeur 3D lissé, dans [0, 1].
fn value_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash13(i);
    let n100 = hash13(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash13(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash13(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash13(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash13(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash13(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash13(i + vec3<f32>(1.0, 1.0, 1.0));
    return mix(mix(mix(n000, n100, u.x), mix(n010, n110, u.x), u.y),
               mix(mix(n001, n101, u.x), mix(n011, n111, u.x), u.y), u.z);
}

// Poussière : bruit à deux octaves qui dérive lentement, facteur de densité autour de 1.
fn dust_factor(P: vec3<f32>, amp: f32, scale: f32, speed: f32) -> f32 {
    let drift = vec3<f32>(1.0, 0.3, 0.6) * (globals.time * speed);
    let q = (P + drift) * scale;
    let n = 0.65 * value_noise(q) + 0.35 * value_noise(q * 2.3 + vec3<f32>(17.0, 5.0, 11.0));
    return max(1.0 + amp * (2.0 * n - 1.0) * 1.6, 0.0);
}

// Rayon vue (origine, direction) d'un uv d'écran, valable en perspective comme en orthographique.
fn view_ray(uv: vec2<f32>) -> array<vec3<f32>, 2> {
    let ndc = uv_to_ndc(uv);
    let Ro = position_ndc_to_view(vec3<f32>(ndc, 1.0));
    let Rd = normalize(position_ndc_to_view(vec3<f32>(ndc, 0.5)) - Ro);
    return array<vec3<f32>, 2>(Ro, Rd);
}

@fragment
fn inject(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let cs = cell_slice(in.position.xy);
    let jit = froxel.jitter.xyz;
    let uv = (vec2<f32>(cs.xy) + jit.xy) / froxel.grid.xy;
    let sf = f32(cs.z) + jit.z;
    let d = froxel_depth(sf);

    let ray = view_ray(uv);
    let Ro_view = ray[0];
    let Rd_view = ray[1];
    let t = (d + Ro_view.z) / (-Rd_view.z);
    let P_view = Ro_view + Rd_view * t;
    let P_world = position_view_to_world(P_view);
    let Rd_world = normalize(direction_view_to_world(Rd_view));

    // Densité : somme des FogVolume (fondu sur les bords de la boîte, décroissance exponentielle en hauteur,
    // poussière). La couleur et l'asymétrie se pondèrent par la diffusion de chaque volume.
    var scattering = 0.0;
    var absorbing = 0.0;
    var scat_col = vec3<f32>(0.0);
    var g_acc = 0.0;
    let n_vol = min(u32(froxel.params1.x), MAX_VOLUMES);
    for (var vi = 0u; vi < n_vol; vi += 1u) {
        let v = &froxel.volumes[vi];
        let local = ((*v).local_from_world * vec4<f32>(P_world, 1.0)).xyz;
        let edge = saturate((vec3<f32>(0.5) - abs(local)) / 0.12);
        let fade = edge.x * edge.y * edge.z;
        if (fade <= 0.0) {
            continue;
        }
        let height = max(dot(P_world - (*v).center_dust.xyz, (*v).up_ground.xyz) - (*v).up_ground.w, 0.0);
        var dens = (*v).color.w * fade * exp(-(*v).p0.w * height);
        if ((*v).center_dust.w > 0.0 && froxel.opts.y > 0.5) {
            dens *= dust_factor(P_world, (*v).center_dust.w, (*v).dust.x, (*v).dust.y);
        }
        let sc = (*v).p0.x * dens;
        scattering += sc;
        absorbing += (*v).p0.y * dens;
        scat_col += (*v).color.rgb * sc;
        g_acc += (*v).p0.z * sc;
    }
    if (scattering + absorbing < 1e-6) {
        return vec4<f32>(0.0);
    }
    let sigma_t = scattering + absorbing;
    let g = g_acc / max(scattering, 1e-6);
    let exposure = view.exposure;
    let local_gain = froxel.gains.x;
    let dir_gain = froxel.gains.y;

    // Ambiant isotrope.
    var S = froxel.ambient.rgb * scattering;

    // Directionnelles à ombres (les volumétriques sont triées en premier).
    for (var light_index = 0u; light_index < lights.n_directional_lights; light_index += 1u) {
        let light = &lights.directional_lights[light_index];
        if (((*light).flags & DIRECTIONAL_LIGHT_FLAGS_VOLUMETRIC_BIT) == 0) {
            break;
        }
        let L = (*light).direction_to_light.xyz;
        let depth_offset = (*light).shadow_depth_bias * L;
        let phase = FRAC_4_PI * henyey_greenstein(g, dot(normalize(L), Rd_world));

        // Hors des cascades (au-delà de la portée des ombres ou hors de la carte) : éclairé, comme
        // `fetch_directional_shadow` de Bevy. Avant (M-20c), 0 : au loin le brouillard absorbait sans
        // rien diffuser, horizon planétaire noir.
        let cascade_index = get_cascade_index(light_index, P_view.z);
        var visibility = 1.0;
        if (cascade_index < (*light).num_cascades) {
            let light_local = world_to_directional_light_local(
                light_index, cascade_index, vec4<f32>(P_world + depth_offset, 1.0));
            if (light_local.w != 0.0) {
                let array_index = i32((*light).depth_texture_base_index + cascade_index);
                visibility = sample_shadow_map_hardware(light_local.xy, light_local.z, array_index);
            }
        }
        if (visibility != 0.0) {
            S += (*light).color.rgb * phase * scat_col * dir_gain * exposure * visibility;
        }
    }

    // Toutes les lumières locales (points et projecteurs) des clusters.
    let is_orthographic = view.clip_from_view[3].w == 1.0;
    let frag_xy = view.main_pass_viewport.xy + uv * view.main_pass_viewport.zw;
    let cluster_index = clustering::view_fragment_cluster_index(frag_xy, P_view.z, is_orthographic);
    var ranges = clustering::unpack_clusterable_object_index_ranges(cluster_index);
    let g_local = froxel.gains.z;
    let local_mix = froxel.gains.w;
    for (var i: u32 = ranges.first_point_light_index_offset;
        i < ranges.first_rect_light_index_offset;
        i = i + 1u)
    {
        let light_id = clustering::get_clusterable_object_id(i);
        let light = &clustered_lights.data[light_id];

        let light_to_frag = (*light).position_radius.xyz - P_world;
        let distance_square = dot(light_to_frag, light_to_frag);
        // Rayon de lissage : 1/(d²+r0²) au lieu de 1/d², pas d'explosion au ras de la lampe (M-42).
        var attenuation = getDistanceAttenuation(distance_square + LOC_R0_SQ, (*light).color_inverse_square_range.w);
        if (attenuation <= 0.0) {
            continue;
        }
        let L = normalize(light_to_frag);
        if (i < ranges.first_spot_light_index_offset) {
            var shadow: f32 = 1.0;
            if (((*light).flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u && froxel.opts.x > 0.5) {
                shadow = fetch_point_shadow_without_normal(light_id, vec4<f32>(P_world, 1.0), in.position.xy);
            }
            attenuation *= shadow;
        } else {
            var spot_dir = vec3<f32>((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
            spot_dir.y = sqrt(max(0.0, 1.0 - spot_dir.x * spot_dir.x - spot_dir.z * spot_dir.z));
            if (((*light).flags & POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u) {
                spot_dir.y = -spot_dir.y;
            }
            let cd = dot(-spot_dir, L);
            let cone = saturate(cd * (*light).light_custom_data.z + (*light).light_custom_data.w);
            attenuation *= cone * cone;
            if (attenuation > 0.0 && ((*light).flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u
                && froxel.opts.x > 0.5) {
                attenuation *= fetch_spot_shadow_without_normal(light_id, vec4<f32>(P_world, 1.0), in.position.xy);
            }
        }
        // Deux lobes : avant (HG, g_local) et isotrope, pour que les cônes ressortent quand on regarde vers la lampe.
        let phase = mix(1.0, henyey_greenstein(g_local, dot(L, Rd_world)), local_mix);
        // Compression de l'intensité : les petites lampes (cantine) dessinent aussi un cône lisible sans que les gros projecteurs saturent.
        let li = (*light).color_inverse_square_range.rgb;
        let lum = max(max(li.r, max(li.g, li.b)), 1.0);
        let comp = clamp(pow(lum / LOC_REF, -LOC_COMP), 0.25, 4.0);
        // Plafond par lumière (M-42) : une seule lampe ne peut pas dépasser LOC_CAP, les cônes des plafonniers restent intacts.
        let contrib = min(li * comp * attenuation * phase, vec3<f32>(LOC_CAP));
        S += contrib * scat_col * local_gain * exposure;
    }

    var result = vec4<f32>(S, sigma_t);

    // Réutilisation temporelle : reprojeter le point dans le froxel de l'image précédente.
    if (froxel.params1.w > 0.5) {
        let prev_clip = froxel.prev_clip_from_world * vec4<f32>(P_world, 1.0);
        if (prev_clip.w > 0.0) {
            let prev_uv = ndc_to_uv(prev_clip.xy / prev_clip.w);
            let near = froxel.params1.y;
            let far = froxel.params1.z;
            let prev_s = froxel.grid.z * log(prev_clip.w / near) / log(far / near);
            if (all(prev_uv >= vec2<f32>(0.0)) && all(prev_uv <= vec2<f32>(1.0))
                && prev_s >= 0.0 && prev_s <= froxel.grid.z)
            {
                let sc = prev_s - 0.5;
                let z0 = i32(floor(sc));
                let hist = mix(hist_slice(prev_uv, z0), hist_slice(prev_uv, z0 + 1), sc - f32(z0));
                result = mix(result, hist, froxel.jitter.w);
            }
        }
    }
    return result;
}

@fragment
fn compose(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let depth = textureLoad(depth_tex, vec2<i32>(in.position.xy), 0);
    let ndc_xy = frag_coord_to_ndc(in.position).xy;
    var d = 1.0e9;
    if (depth > 0.0) {
        d = -position_ndc_to_view(vec3<f32>(ndc_xy, depth)).z;
    }
    let uv = frag_coord_to_uv(in.position.xy);
    let near = froxel.params1.y;
    let far = froxel.params1.z;
    let s = clamp(froxel.grid.z * log(max(d, near) / near) / log(far / near), 0.0, froxel.grid.z);
    let i0 = floor(s);
    let f = s - i0;
    let i0i = i32(i0);

    // A(i) = valeur accumulée à la frontière i ; A(0) = pas de brouillard.
    var a0 = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (i0i > 0) {
        a0 = integ_slice(uv, i0i - 1);
    }
    let a1 = integ_slice(uv, i0i);
    let r = mix(a0, a1, f);
    return vec4<f32>(r.rgb, 1.0 - r.a);
}

fn fetch_point_shadow_without_normal(light_id: u32, frag_position: vec4<f32>, frag_coord_xy: vec2<f32>) -> f32 {
    let light = &clustered_lights.data[light_id];
    let surface_to_light = (*light).position_radius.xyz - frag_position.xyz;
    let surface_to_light_abs = abs(surface_to_light);
    let distance_to_light = max(surface_to_light_abs.x, max(surface_to_light_abs.y, surface_to_light_abs.z));
    let depth_offset = (*light).shadow_depth_bias * normalize(surface_to_light.xyz);
    let offset_position = frag_position.xyz + depth_offset;
    let frag_ls = offset_position.xyz - (*light).position_radius.xyz;
    let abs_position_ls = abs(frag_ls);
    let major_axis_magnitude = max(abs_position_ls.x, max(abs_position_ls.y, abs_position_ls.z));
    let zw = -major_axis_magnitude * (*light).light_custom_data.xy + (*light).light_custom_data.zw;
    let depth = zw.x / zw.y;
    let flip_z = vec3(1.0, 1.0, -1.0);
    return sample_shadow_cubemap(frag_ls * flip_z, distance_to_light, depth, light_id, frag_coord_xy);
}

fn fetch_spot_shadow_without_normal(light_id: u32, frag_position: vec4<f32>, frag_coord_xy: vec2<f32>) -> f32 {
    let light = &clustered_lights.data[light_id];
    let surface_to_light = (*light).position_radius.xyz - frag_position.xyz;
    var spot_dir = vec3<f32>((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
    spot_dir.y = sqrt(max(0.0, 1.0 - spot_dir.x * spot_dir.x - spot_dir.z * spot_dir.z));
    if (((*light).flags & POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u) {
        spot_dir.y = -spot_dir.y;
    }
    let fwd = -spot_dir;
    let offset_position =
        -surface_to_light
        + ((*light).shadow_depth_bias * normalize(surface_to_light));
    let light_inv_rot = orthonormalize(fwd);
    let projected_position = offset_position * light_inv_rot;
    let f_div_minus_z = 1.0 / ((*light).spot_light_tan_angle * -projected_position.z);
    let shadow_xy_ndc = projected_position.xy * f_div_minus_z;
    let shadow_uv = shadow_xy_ndc * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
    // 0.1 doit correspondre à POINT_LIGHT_NEAR_Z
    let depth = 0.1 / -projected_position.z;
    return sample_shadow_map(
        shadow_uv,
        depth,
        i32(light_id) + lights.spot_light_shadowmap_offset,
        frag_coord_xy,
        SPOT_SHADOW_TEXEL_SIZE
    );
}
