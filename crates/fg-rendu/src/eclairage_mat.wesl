// Éclairage des surfaces mates (arbres, murs, toits) : les mêmes formules que `apply_pbr_lighting` de Bevy pour le soleil,
// le ciel et l'ambiance, sans ce qui est presque nul sur une surface mate : les reflets (soleil et ciel), leur table, et le
// parcours des lumières ponctuelles. Les vitres (réflectance haute) et les réglages avec ombres portées passent par le
// calcul complet.
import bevy_pbr::render::{
    mesh_view_bindings as liaisons,
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    pbr_types::PbrInput,
    pbr_functions::apply_pbr_lighting,
    pbr_ambient::ambient_light,
};
@if(ATMOSPHERE) import bevy_pbr::atmosphere::functions::{calculate_visible_sun_ratio, clamp_to_surface};
@if(ATMOSPHERE) import bevy_pbr::atmosphere::bruneton_functions::transmittance_lut_r_mu_to_uv;
import bevy_render::maths::{PI, quat_rotate};

// Au-delà, les reflets se voient : calcul complet.
const REFLECTANCE_MATE: f32 = 0.15;

fn schlick(f90: f32, cos: f32) -> f32 {
    return 1.0 + (f90 - 1.0) * pow(1.0 - cos, 5.0);
}

fn eclairer_mat(p: PbrInput) -> vec4<f32> {
    let reflectance = max(p.material.reflectance.x, max(p.material.reflectance.y, p.material.reflectance.z));
    let ombres = liaisons::lights.n_directional_lights > 0u
        && (liaisons::lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u;
    if reflectance > REFLECTANCE_MATE || p.material.metallic > 0.0 || ombres {
        return apply_pbr_lighting(p);
    }
    let base = p.material.base_color;
    let couleur = base.rgb;
    let N = p.N;
    let V = p.V;
    let NdotV = max(dot(N, V), 0.0001);
    let rugosite = clamp(p.material.perceptual_roughness, 0.089, 1.0);
    let r2 = rugosite * rugosite;
    let F0 = vec3<f32>(0.16 * reflectance * reflectance);

    var direct = vec3<f32>(0.0);
    if liaisons::lights.n_directional_lights > 0u {
        let soleil = &liaisons::lights.directional_lights[0];
        let L = (*soleil).direction_to_light.xyz;
        let H = normalize(L + V);
        let NdotL = saturate(dot(N, L));
        let LdotH = saturate(dot(L, H));
        let f90 = 0.5 + 2.0 * r2 * LdotH * LdotH;
        direct = couleur * (schlick(f90, NdotL) * schlick(f90, NdotV) / PI) * NdotL * (*soleil).color.rgb;
        @if(ATMOSPHERE)
        {
            let atmosphere = liaisons::atmosphere;
            let place = clamp_to_surface(atmosphere, (liaisons::atmosphere.world_to_atmosphere * vec4(p.world_position.xyz, 1.0)).xyz);
            let rayon = length(place);
            let mu = dot(L, normalize(place));
            let uv = transmittance_lut_r_mu_to_uv(liaisons::atmosphere, rayon, mu);
            let transmis = textureSampleLevel(liaisons::atmosphere_transmittance_texture, liaisons::atmosphere_transmittance_sampler, uv, 0.0).rgb;
            direct *= transmis * calculate_visible_sun_ratio(atmosphere, rayon, mu, (*soleil).sun_disk_angular_size);
        }
    }

    var indirect = ambient_light(p.world_position, N, V, NdotV, couleur, F0, rugosite, p.diffuse_occlusion);
    @if(ENVIRONMENT_MAP)
    {
        if liaisons::light_probes.view_cubemap_index >= 0 {
            var sens = quat_rotate(liaisons::light_probes.view_rotation, N);
            sens.z = -sens.z;
            var ciel = vec3<f32>(0.0);
            @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
            {
                ciel = textureSampleLevel(liaisons::diffuse_environment_maps[liaisons::light_probes.view_cubemap_index], liaisons::environment_map_sampler, sens, 0.0).rgb;
            }
            @if(!MULTIPLE_LIGHT_PROBES_IN_ARRAY)
            {
                ciel = textureSampleLevel(liaisons::diffuse_environment_map, liaisons::environment_map_sampler, sens, 0.0).rgb;
            }
            indirect += couleur * (1.0 - F0) * ciel * liaisons::light_probes.intensity_for_view * p.diffuse_occlusion;
        }
    }

    let emis = p.material.emissive;
    let lueur = emis.rgb * base.a * mix(1.0, liaisons::view.exposure, emis.a);
    return vec4<f32>(liaisons::view.exposure * (direct + indirect) + lueur, base.a);
}
