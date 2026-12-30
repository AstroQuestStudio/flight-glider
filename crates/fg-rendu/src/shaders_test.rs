//! Un shader mal écrit n'échoue qu'au lancement du jeu (et l'objet disparaît sans bruit) : on les analyse tous ici.

#[test]
fn tous_les_shaders_s_analysent() {
    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut lus = 0;
    for entree in std::fs::read_dir(dossier).expect("dossier des sources") {
        let chemin = entree.expect("entrée").path();
        if chemin.extension().is_none_or(|e| e != "wesl") {
            continue;
        }
        let source = std::fs::read_to_string(&chemin).expect("shader lisible");
        if let Err(e) = source.parse::<wesl::syntax::TranslationUnit>() {
            panic!("{} : {e}", chemin.display());
        }
        lus += 1;
    }
    assert!(lus >= 10, "{lus} shaders seulement");
}

/// Types, liaisons et barrières vérifiés par le même analyseur que la carte graphique (`naga`).
fn valider(nom: &str, wgsl: &str) {
    let module = naga::front::wgsl::parse_str(wgsl)
        .unwrap_or_else(|e| panic!("{nom} : {}", e.emit_to_string(wgsl)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::default(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{nom} : {}", e.emit_to_string(wgsl)));
}

#[test]
fn le_calcul_des_nuages_se_valide() {
    valider("ciel_nuages.wesl", include_str!("ciel_nuages.wesl"));
}

/// La composition importe des modules de Bevy : des bouchons aux mêmes noms suffisent à vérifier ses propres lignes.
#[test]
fn la_composition_des_nuages_se_valide() {
    let mut fichiers = wesl::resolver::VirtualResolver::new();
    let mut ajouter = |chemin: &str, source: &'static str| {
        fichiers.add_module(chemin.parse().expect("chemin de module"), source.into());
    };
    ajouter("package::compose", include_str!("ciel_compose.wesl"));
    ajouter("constants", "const MATERIAL_BIND_GROUP = 3;");
    ajouter(
        "bevy_pbr::render::forward_io",
        "struct VertexOutput { @builtin(position) position: vec4<f32>, @location(0) world_position: vec4<f32> }",
    );
    ajouter(
        "bevy_pbr::render::mesh_view_bindings",
        "struct View { world_position: vec3<f32>, exposure: f32 }
         struct Light { direction_to_light: vec3<f32> }
         struct Lights { n_directional_lights: u32, directional_lights: array<Light, 1> }
         @group(0) @binding(0) var<uniform> view: View;
         @group(0) @binding(1) var<uniform> lights: Lights;",
    );
    ajouter(
        "bevy_pbr::render::view_transformations",
        "fn position_world_to_clip(p: vec3<f32>) -> vec4<f32> { return vec4<f32>(p, 1.0); }",
    );
    ajouter(
        "bevy_pbr::render::pbr_types",
        "const STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT: u32 = 1u;
         struct Matiere { flags: u32 }
         struct PbrInput { material: Matiere, frag_coord: vec4<f32>, world_position: vec4<f32> }
         fn pbr_input_new() -> PbrInput { var p: PbrInput; return p; }",
    );
    ajouter(
        "bevy_pbr::render::pbr_functions",
        "import bevy_pbr::render::pbr_types::PbrInput;
         fn main_pass_post_lighting_processing(p: PbrInput, c: vec4<f32>) -> vec4<f32> { return c; }",
    );
    // Comme Bevy : la visibilité des déclarations n'est pas vérifiée.
    let options = wesl::CompileOptions {
        visibility: false,
        ..Default::default()
    };
    let compile = wesl::compile(
        &"package::compose".parse().expect("chemin principal"),
        &options,
        &fichiers,
    )
    .unwrap_or_else(|e| panic!("ciel_compose.wesl : {e}"));
    valider("ciel_compose.wesl", &compile.to_string());
}
