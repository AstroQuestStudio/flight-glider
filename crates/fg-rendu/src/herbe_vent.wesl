// Vent dans l'herbe : même shader de sommets que celui de Bevy (sans morphs ni os, inutiles ici), plus un déplacement horizontal
// de la pointe des brins. Le poids du vent est l'alpha de la couleur de sommet (0 au pied, 1 à la pointe) ; le maillage d'herbe a
// toujours positions, normales et couleurs. Le fragment est celui de Bevy. Rafale = deux sinus de phases différentes selon la
// position dans le monde, donc des vagues qui traversent le pré.
import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
};

struct Wind {
    // x : temps (s), y : amplitude à la pointe (m), zw : réservé.
    tune: vec4<f32>,
    // Le vent de la météo : xy direction (x, z de rendu), z chemin parcouru par les rafales (m), w force de 0 à 1.
    brise: vec4<f32>,
    // xy : source souffle remorqueur/planeur (XZ monde rendu), z : rayon efficace (m), w : amplitude couchement (m).
    wash: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> wind: Wind;

@vertex
fn vertex(vertex_no_morph: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_no_morph, vertex_no_morph.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);

    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_no_morph.instance_index);

    var world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    let weight = vertex.color.w;
    let t = wind.tune.x;
    let phase = world_position.x * 0.31 + world_position.z * 0.23;
    let gust = sin(t * 1.6 + phase) + 0.5 * sin(t * 2.9 + phase * 2.1 + 1.3);
    // Mêmes vagues de rafales que les brins du sol (`herbe_gpu.wesl`).
    let le_long = dot(world_position.xz, wind.brise.xy);
    let en_travers = dot(world_position.xz, vec2<f32>(-wind.brise.y, wind.brise.x));
    let vague = sin((le_long - wind.brise.z) * 0.5235988 + 2.0 * sin(en_travers * 0.19));
    let couche = wind.tune.y * weight * wind.brise.w * (2.6 + 2.0 * vague);
    let agite = wind.tune.y * weight * (0.3 + 0.7 * wind.brise.w);
    world_position.x += wind.brise.x * couche + agite * gust;
    world_position.z += wind.brise.y * couche + agite * 0.6 * sin(t * 1.2 + phase * 0.8);
    world_position.y -= 0.3 * couche;

    // Souffle d'hélice et sillage rasant : couche radialement les brins autour de l'aéronef proche du sol.
    if wind.wash.w > 0.001 && wind.wash.z > 0.5 {
        let dvec = world_position.xz - wind.wash.xy;
        let dist = length(dvec);
        if dist < wind.wash.z && dist > 0.05 {
            let k = 1.0 - dist / wind.wash.z;
            let push = (k * k) * weight * wind.wash.w;
            let dir = dvec / dist;
            world_position.x += dir.x * push;
            world_position.z += dir.y * push;
            world_position.y -= push * 0.35;
        }
    }

    out.world_position = world_position;
    out.position = position_world_to_clip(world_position.xyz);
    out.color = vertex.color;

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_no_morph.instance_index;

    return out;
}
