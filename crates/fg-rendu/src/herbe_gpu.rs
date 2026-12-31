//! Herbe dense autour du terrain, placée par la carte graphique (voir `herbe_gpu.wesl`). Trois anneaux de grilles fixes
//! suivent la caméra : très serrés sous les pieds, puis de plus en plus clairsemés et larges. Le processeur ne construit
//! les grilles et la carte des altitudes qu'une fois ; ensuite seuls quelques nombres changent à chaque image.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef};
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
    MaterialPlugin,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, PrimitiveTopology, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;

use crate::ground_detail::{BandeTondue, Champs, PARCELLES_COTE_M, PhotoFine, SolsRevetus};
use crate::{CameraSim, RenderOrigin, TerrainSeed};
use fg_sim::fg_zone::parcelles::CULTURES;

/// Écart entre brins (m), rayons intérieur et extérieur, largeur d'un brin (m), par anneau. Valeurs d'habillage.
const ANNEAUX: [[f32; 4]; 3] = [
    [0.06, 0.0, 11.0, 0.024],
    [0.25, 10.0, 38.0, 0.075],
    [0.75, 33.0, 105.0, 0.22],
];
/// Densité de réglage pour laquelle les écarts ci-dessus valent tels quels.
const DENSITE_REF: f32 = 30.0;
/// Maille du terrain affiché près du site (m), et demi-côté de la carte des altitudes en mailles.
const MAILLE_M: f64 = 16.0;
const DEMI_MAILLES: usize = 40;
/// L'herbe de la carte graphique couvre la photo fine ; au-delà de ce demi-côté, celle du processeur prend le relais.
pub const DEMI_ZONE_M: f64 = crate::ign_stream::FINE_COTE_M * 0.5 - 100.0;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct Reglage {
    anneau: Vec4,
    grille: Vec4,
    origine: Vec4,
    vent: Vec4,
    brise: Vec4,
    souffle: Vec4,
    ombre: Vec4,
    piste: Vec4,
    piste_dim: Vec4,
    /// x : 1 / côté de la carte des champs (m), y : 1 si elle est là, z : part de la floraison.
    parc: Vec4,
    saison: Vec4,
    cultures: [Vec4; CULTURES],
    plantes: [Vec4; CULTURES],
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct HerbeGpu {
    #[uniform(100)]
    reglage: Reglage,
    #[texture(101)]
    #[sampler(102)]
    photo: Handle<Image>,
    #[texture(103)]
    sols: Option<Handle<Image>>,
    #[texture(104, sample_type = "float", filterable = false)]
    altitudes: Handle<Image>,
    #[texture(105)]
    ombre: Handle<Image>,
    #[texture(106)]
    parcelles: Option<Handle<Image>>,
}

impl MaterialExtension for HerbeGpu {
    fn vertex_shader() -> ShaderRef {
        "embedded://fg_rendu/herbe_gpu.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/herbe_gpu.wesl".into()
    }

    // Les passes préalables et d'ombre ne connaîtraient pas la place des brins.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let sommets = layout
            .0
            .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?;
        descriptor.vertex.buffers = vec![sommets];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub type HerbeGpuMaterial = ExtendedMaterial<StandardMaterial, HerbeGpu>;

#[derive(Component)]
pub struct Anneau;

/// Les anneaux en place, et la densité pour laquelle ils ont été construits.
#[derive(Resource, Default)]
pub struct HerbeProche {
    materiaux: Vec<Handle<HerbeGpuMaterial>>,
    densite: f64,
    portee: f32,
    /// Point du repère local autour duquel la carte des altitudes est prise.
    centre: (f64, f64),
    // Reçu une fois par installation effectivement rendue visible pour le banc A/B.
    diagnostic: Option<(bool, u32, u32)>,
}

impl HerbeProche {
    /// L'herbe de la carte graphique habille-t-elle le point `(x, y)` du repère local ?
    pub fn couvre(&self, x: f64, y: f64) -> bool {
        !self.materiaux.is_empty() && x.abs() < DEMI_ZONE_M && y.abs() < DEMI_ZONE_M
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "herbe_gpu.wesl");
    app.add_plugins(MaterialPlugin::<HerbeGpuMaterial>::default())
        .init_resource::<HerbeProche>();
}

/// Part des fleurs dans l'herbe selon le mois (pâquerettes et pissenlits : surtout au printemps). Habillage.
fn floraison(mois: u32) -> f32 {
    match mois {
        4 | 5 => 1.0,
        6 => 0.8,
        3 | 7 | 8 => 0.4,
        9 => 0.3,
        10 => 0.1,
        _ => 0.0,
    }
}

/// Brins par côté de la grille d'un anneau d'écart `ecart` et de rayon `rayon`.
fn cote_grille(ecart: f32, rayon: f32) -> u32 {
    (2.0 * rayon / ecart).ceil() as u32 + 1
}

/// Grille de `n` × `n` brins : position = (colonne, sommet du brin, rangée) ; trois triangles par brin.
fn grille(n: u32) -> Mesh {
    let brins = (n * n) as usize;
    let mut positions = Vec::with_capacity(brins * 5);
    let mut indices = Vec::with_capacity(brins * 9);
    for j in 0..n {
        for i in 0..n {
            let base = positions.len() as u32;
            for k in 0..5 {
                positions.push([i as f32, k as f32, j as f32]);
            }
            indices.extend([0, 1, 2, 1, 3, 2, 2, 3, 4].map(|k| base + k));
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

/// Un seul gabarit pour les trois anneaux : une tuile carrée de brins voisins, repérée par le MeshTag (colonne sur les
/// 16 bits bas, rangée sur les bits hauts). Les tuiles hors du champ ou hors de l'anneau ne sont pas dessinées ; le
/// programme écarte ce qui dépasse de la grille.
const COTE_TUILE: u32 = 32;
const BRINS_PAR_BLOC: u32 = COTE_TUILE * COTE_TUILE;
const _: () = assert!(BRINS_PAR_BLOC * 5 <= u16::MAX as u32 + 1);

/// Débord maximal d'un brin autour de sa place dans la grille (m) : culture haute penchée, vent et souffle compris.
const DEBORD_M: f64 = 2.5;

/// Une tuile d'un anneau, en brins de sa grille.
#[derive(Component, Clone, Copy)]
pub struct Tuile {
    colonne: u32,
    rangee: u32,
    /// Côté de la grille (brins), écart (m), rayons intérieur et extérieur (m).
    n: u32,
    ecart: f32,
    dedans: f32,
    dehors: f32,
}

/// Les intervalles (un ou deux) où le repli autour de l'œil pose les brins de `premier` à `dernier` (m dans la grille).
fn replis(premier: f64, dernier: f64, oeil: f64, tour: f64) -> [Option<(f64, f64)>; 2] {
    let milieu = 0.5 * (premier + dernier);
    let decale = ((oeil - milieu) / tour + 0.5).floor() * tour;
    let (a, b) = (premier + decale, dernier + decale);
    let (bas, haut) = (oeil - 0.5 * tour, oeil + 0.5 * tour);
    if a < bas {
        [Some((bas, b)), Some((a + tour, haut))]
    } else if b > haut {
        [Some((a, haut)), Some((bas, b - tour))]
    } else {
        [Some((a, b)), None]
    }
}

impl Tuile {
    /// Rectangle (ouest, sud, est, nord, repère local) des brins que la tuile peut montrer quand l'œil est en `(x, y)` ;
    /// `None` si tous sont hors de l'anneau.
    fn emprise(&self, x: f64, y: f64) -> Option<(f64, f64, f64, f64)> {
        let ecart = f64::from(self.ecart);
        let tour = f64::from(self.n) * ecart;
        let axe = |debut: u32, oeil: f64| {
            let fin = (debut + COTE_TUILE).min(self.n) - 1;
            replis(f64::from(debut) * ecart, f64::from(fin) * ecart, oeil, tour)
        };
        // Marge : la dispersion des pieds, le rapprochement des touffes et des rangs.
        let marge = 2.0 * ecart + 1.0;
        let mut emprise: Option<(f64, f64, f64, f64)> = None;
        for (o, e) in axe(self.colonne * COTE_TUILE, x).into_iter().flatten() {
            for (s, n) in axe(self.rangee * COTE_TUILE, y).into_iter().flatten() {
                let (o, s, e, n) = (o - marge, s - marge, e + marge, n + marge);
                let proche = (x - x.clamp(o, e)).hypot(y - y.clamp(s, n));
                let lointain = (x - o)
                    .abs()
                    .max((x - e).abs())
                    .hypot((y - s).abs().max((y - n).abs()));
                if proche > f64::from(self.dehors) || lointain < 0.7 * f64::from(self.dedans) {
                    continue;
                }
                emprise = Some(emprise.map_or((o, s, e, n), |a| {
                    (a.0.min(o), a.1.min(s), a.2.max(e), a.3.max(n))
                }));
            }
        }
        emprise
    }
}

fn grille_bloc() -> Mesh {
    let mut positions = Vec::with_capacity(BRINS_PAR_BLOC as usize * 5);
    let mut indices = Vec::with_capacity(BRINS_PAR_BLOC as usize * 9);
    for local in 0..BRINS_PAR_BLOC {
        let base = (local * 5) as u16;
        for k in 0..5 {
            // Le z négatif distingue le gabarit des grilles complètes, même au bloc 0.
            positions.push([local as f32, k as f32, -1.0]);
        }
        indices.extend([0, 1, 2, 1, 3, 2, 2, 3, 4].map(|k| base + k));
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U16(indices))
}

/// Distance (m) à laquelle la caméra s'éloigne du centre avant que la carte des altitudes soit reprise.
const RECENTRE_M: f64 = 128.0;

/// Altitudes du terrain affiché aux sommets de ses mailles de 16 m autour de `centre`, pris sur ces mailles (colonne vers
/// l'est, ligne vers le nord).
fn carte_altitudes(centre: (f64, f64), hauteur: impl Fn(f64, f64) -> f64) -> Image {
    let n = 2 * DEMI_MAILLES + 1;
    let mut data = Vec::with_capacity(n * n * 4);
    for j in 0..n {
        for i in 0..n {
            let v = |k: usize| (k as f64 - DEMI_MAILLES as f64) * MAILLE_M;
            data.extend((hauteur(centre.0 + v(i), centre.1 + v(j)) as f32).to_le_bytes());
        }
    }
    Image::new(
        Extent3d {
            width: n as u32,
            height: n as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R32Float,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Pose les anneaux quand la photo fine du terrain est là, et les refait si elle ou le réglage changent.
pub fn poser(
    mut commands: Commands,
    args: Res<crate::Args>,
    mut herbe: ResMut<HerbeProche>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<HerbeGpuMaterial>>,
    mut images: ResMut<Assets<Image>>,
    data: Res<crate::herbe_view::GrassData>,
    ts: Res<TerrainSeed>,
    fine: Option<Res<PhotoFine>>,
    sols: Option<Res<SolsRevetus>>,
    champs: Option<Res<Champs>>,
    anneaux: Query<Entity, With<Anneau>>,
) {
    let voulue = if fine.is_some() && data.radius > 0.0 {
        data.density
    } else {
        0.0
    };
    let neuve = fine.as_ref().is_some_and(|f| f.is_changed())
        || sols.as_ref().is_some_and(|s| s.is_changed())
        || champs.as_ref().is_some_and(|c| c.is_changed());
    if !neuve && herbe.densite == voulue && herbe.portee == data.portee {
        return;
    }
    for e in &anneaux {
        commands.entity(e).despawn();
    }
    herbe.materiaux.clear();
    herbe.diagnostic = None;
    herbe.densite = voulue;
    herbe.portee = data.portee;
    let Some(fine) = fine.filter(|_| voulue > 0.0) else {
        return;
    };
    let ground = ts.ground.clone();
    herbe.centre = (0.0, 0.0);
    let altitudes = images.add(carte_altitudes(herbe.centre, |x, y| {
        crate::terrain::hauteur_maillage(&*ground, x, y)
    }));
    let serre = (DENSITE_REF / voulue as f32).sqrt().clamp(0.7, 2.5);
    let mode = std::env::var("FG_HERBE_BLOCS").ok();
    // Gabarit partagé par défaut ; `FG_HERBE_BLOCS=0` revient aux trois grilles complètes, pour comparer.
    let blocs = mode.as_deref() != Some("0");
    let gabarit = blocs.then(|| meshes.add(grille_bloc()));
    let mut candidats = 0;
    let mut entites = 0;
    let portee = data.portee.clamp(0.5, 2.0);
    let floraison = floraison(args.lancement.month.unwrap_or(7));
    let saison = crate::saison::Saison::du_mois(args.lancement.month.unwrap_or(7));
    for [ecart, dedans, dehors, largeur] in ANNEAUX {
        let ecart = ecart * serre;
        let (dedans, dehors) = (dedans * portee, dehors * portee);
        let n = cote_grille(ecart, dehors);
        let material = materials.add(HerbeGpuMaterial {
            base: StandardMaterial {
                unlit: true,
                ..default()
            },
            extension: HerbeGpu {
                reglage: Reglage {
                    anneau: Vec4::new(ecart, dedans, dehors, largeur * serre),
                    grille: Vec4::new(
                        n as f32,
                        crate::ign_stream::FINE_COTE_M as f32,
                        f32::from(u8::from(sols.is_some())),
                        DEMI_MAILLES as f32,
                    ),
                    parc: Vec4::new(
                        (1.0 / PARCELLES_COTE_M) as f32,
                        f32::from(u8::from(champs.is_some())),
                        floraison,
                        saison.hauteur,
                    ),
                    saison: saison.uniforme(),
                    cultures: champs
                        .as_ref()
                        .map_or([Vec4::ZERO; CULTURES], |c| c.cultures),
                    plantes: champs
                        .as_ref()
                        .map_or([Vec4::ZERO; CULTURES], |c| c.plantes),
                    ..default()
                },
                photo: fine.handle().clone(),
                sols: sols.as_ref().map(|s| s.distances().clone()),
                altitudes: altitudes.clone(),
                ombre: crate::ombres::CARTE,
                parcelles: champs.as_ref().map(|c| c.image.clone()),
            },
        });
        let mesh = gabarit.clone().unwrap_or_else(|| meshes.add(grille(n)));
        candidats += n * n;
        let tuiles = if blocs { n.div_ceil(COTE_TUILE) } else { 1 };
        for rangee in 0..tuiles {
            for colonne in 0..tuiles {
                let mut entite = commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                    NotShadowCaster,
                    Anneau,
                ));
                if blocs {
                    entite.insert((
                        MeshTag::new(colonne | (rangee << 16)),
                        Aabb::default(),
                        // Sans quoi le moteur remet à chaque image la boîte du gabarit, et écarte des tuiles visibles.
                        NoAutoAabb,
                        Tuile {
                            colonne,
                            rangee,
                            n,
                            ecart,
                            dedans,
                            dehors,
                        },
                    ));
                } else {
                    entite.insert(NoFrustumCulling);
                }
                entites += 1;
            }
        }
        herbe.materiaux.push(material);
    }
    if mode.is_some() {
        herbe.diagnostic = Some((blocs, candidats, entites));
    }
}

/// Reporte à chaque image ce qui change : origine, vent, souffle, ombres des nuages, bande tondue.
pub fn suivre(
    mut herbe: ResMut<HerbeProche>,
    mut images: ResMut<Assets<Image>>,
    champs: Option<Res<Champs>>,
    time: Res<Time>,
    clock: Res<crate::Clock>,
    brise: Res<crate::brise::Brise>,
    origin: Res<RenderOrigin>,
    cam: Res<CameraSim>,
    data: Res<crate::herbe_view::GrassData>,
    ts: Res<TerrainSeed>,
    ombres: Res<crate::ombres::Ombres>,
    bande: Option<Res<BandeTondue>>,
    mut materials: ResMut<Assets<HerbeGpuMaterial>>,
    mut anneaux: Query<(&mut Visibility, Option<&Tuile>, Option<&mut Aabb>), With<Anneau>>,
) {
    if herbe.materiaux.is_empty() {
        return;
    }
    // Trop haut ou trop loin du terrain : rien à dessiner.
    let (x, y) = (cam.pos.x, cam.pos.y);
    // Les cultures poussent partout où la carte des champs va ; l'herbe, sur la photo fine du terrain.
    let demi = PARCELLES_COTE_M * 0.5 - 200.0;
    let cultures = champs.is_some() && x.abs() < demi && y.abs() < demi;
    let voit = (herbe.couvre(x, y) || cultures) && cam.pos.z - ts.ground.height(x, y) < 90.0;
    for (mut v, tuile, boite) in &mut anneaux {
        let emprise = tuile.filter(|_| voit).map(|t| t.emprise(x, y));
        v.set_if_neq(if voit && emprise != Some(None) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        // La boîte de la tuile, repère de rendu : le moteur écarte celles qui sont hors du champ.
        if let (Some(Some((o, s, e, n))), Some(mut boite)) = (emprise, boite) {
            let sols = [
                (o, s),
                (o, n),
                (e, s),
                (e, n),
                (0.5 * (o + e), 0.5 * (s + n)),
            ]
            .map(|(a, b)| ts.ground.height(a, b));
            let bas = sols.iter().copied().fold(f64::INFINITY, f64::min) - 4.0;
            let haut = sols.iter().copied().fold(f64::NEG_INFINITY, f64::max) + 4.0 + DEBORD_M;
            *boite = Aabb::from_min_max(
                Vec3::new(
                    (o - DEBORD_M - origin.0.x) as f32,
                    bas as f32,
                    (origin.0.y - n - DEBORD_M) as f32,
                ),
                Vec3::new(
                    (e + DEBORD_M - origin.0.x) as f32,
                    haut as f32,
                    (origin.0.y - s + DEBORD_M) as f32,
                ),
            );
        }
    }
    if !voit {
        return;
    }
    let mut altitudes = None;
    if (x - herbe.centre.0).abs().max((y - herbe.centre.1).abs()) > RECENTRE_M {
        let cale = |v: f64| (v / MAILLE_M).round() * MAILLE_M;
        herbe.centre = (cale(x), cale(y));
        altitudes = Some(images.add(carte_altitudes(herbe.centre, |x, y| {
            crate::terrain::hauteur_maillage(&*ts.ground, x, y)
        })));
    }
    let centre = herbe.centre;
    if let Some((blocs, candidats, entites)) = herbe.diagnostic {
        herbe.diagnostic = None;
        let mode = u8::from(blocs);
        eprintln!("FG_HERBE_VISIBLE mode={mode} candidats={candidats} entites={entites}");
    }
    let souffle = crate::herbe_view::souffle(&clock, origin.0);
    let ombre = ombres.uniforme(origin.0, clock.sim.atmo.cond.wind, clock.cur.time);
    let (piste, piste_dim) = bande.map_or((Vec4::ZERO, Vec4::ZERO), |b| b.uniformes(origin.0));
    for h in &herbe.materiaux {
        if let Some(mut m) = materials.get_mut(h) {
            if let Some(a) = altitudes.as_ref() {
                m.extension.altitudes = a.clone();
            }
            let r = &mut m.extension.reglage;
            r.origine = Vec4::new(
                origin.0.x as f32,
                origin.0.y as f32,
                centre.0 as f32,
                centre.1 as f32,
            );
            r.vent = Vec4::new(time.elapsed_secs_wrapped(), data.wind, 0.0, 0.0);
            r.brise = brise.uniforme();
            r.souffle = souffle;
            r.ombre = ombre;
            r.piste = piste;
            r.piste_dim = piste_dim;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_anneaux_se_recouvrent_et_restent_sous_le_demi_million_de_brins() {
        let mut brins = 0;
        for (k, [ecart, dedans, dehors, _]) in ANNEAUX.into_iter().enumerate() {
            brins += cote_grille(ecart, dehors).pow(2);
            // La grille repliée couvre bien son rayon.
            assert!(cote_grille(ecart, dehors) as f32 * ecart >= 2.0 * dehors);
            if k > 0 {
                assert!(dedans < ANNEAUX[k - 1][2], "trou entre deux anneaux");
            }
        }
        assert!((150_000..500_000).contains(&brins), "{brins}");
    }

    #[test]
    fn la_grille_a_cinq_sommets_et_trois_triangles_par_brin() {
        let m = grille(4);
        assert_eq!(m.count_vertices(), 16 * 5);
        assert_eq!(m.indices().map(Indices::len), Some(16 * 9));
    }

    #[test]
    fn gabarit_partage_avec_la_meme_topologie() {
        let m = grille_bloc();
        assert_eq!(m.count_vertices(), BRINS_PAR_BLOC as usize * 5);
        let Some(Indices::U16(indices)) = m.indices() else {
            panic!("indices 16 bits attendus");
        };
        assert_eq!(indices.len(), BRINS_PAR_BLOC as usize * 9);
        for (i, triangle) in indices.as_chunks::<9>().0.iter().enumerate() {
            let base = (i * 5) as u16;
            assert_eq!(*triangle, [0, 1, 2, 1, 3, 2, 2, 3, 4].map(|k| base + k));
        }
    }

    /// Tout brin que le programme garde (replié autour de l'œil, dans son anneau) est dans le rectangle de sa tuile :
    /// ne pas dessiner les autres tuiles ne change donc rien à l'image.
    #[test]
    fn aucun_brin_visible_ne_sort_de_sa_tuile() {
        for [ecart, dedans, dehors, _] in ANNEAUX {
            let n = cote_grille(ecart, dehors);
            let tour = f64::from(n) * f64::from(ecart);
            for (x, y) in [
                (0.0, 0.0),
                (3.3, -7.9),
                (-512.4, 1203.7),
                (tour * 0.5, -tour * 1.5),
            ] {
                // Un brin sur sept suffit : les rangées et colonnes extrêmes de chaque tuile sont tirées en plus.
                for j in (0..n).filter(|j| j % 7 == 0 || (j % COTE_TUILE).is_multiple_of(31)) {
                    for i in (0..n).filter(|i| i % 5 == 0 || (i % COTE_TUILE).is_multiple_of(31)) {
                        let pose = |k: u32, oeil: f64| {
                            let g = f64::from(k) * f64::from(ecart);
                            g + ((oeil - g) / tour + 0.5).floor() * tour
                        };
                        let (px, py) = (pose(i, x), pose(j, y));
                        let d = (px - x).hypot(py - y);
                        let dedans_min = 0.7 * f64::from(dedans);
                        if d >= f64::from(dehors) || (dedans > 0.0 && d <= dedans_min) {
                            continue;
                        }
                        let tuile = Tuile {
                            colonne: i / COTE_TUILE,
                            rangee: j / COTE_TUILE,
                            n,
                            ecart,
                            dedans,
                            dehors,
                        };
                        let (o, s, e, nord) = tuile.emprise(x, y).expect("tuile écartée à tort");
                        assert!(px >= o && px <= e && py >= s && py <= nord, "{px} {py}");
                    }
                }
            }
        }
    }

    #[test]
    fn les_tuiles_hors_de_l_anneau_sont_ecartees() {
        let [ecart, dedans, dehors, _] = ANNEAUX[2];
        let n = cote_grille(ecart, dehors);
        let tuiles = n.div_ceil(COTE_TUILE);
        let vues = (0..tuiles * tuiles)
            .filter(|k| {
                Tuile {
                    colonne: k % tuiles,
                    rangee: k / tuiles,
                    n,
                    ecart,
                    dedans,
                    dehors,
                }
                .emprise(0.0, 0.0)
                .is_some()
            })
            .count();
        assert!(vues < (tuiles * tuiles) as usize, "{vues}");
    }

    #[test]
    fn la_carte_des_altitudes_est_rangee_d_ouest_en_est_puis_du_sud_au_nord() {
        let img = carte_altitudes((0.0, 0.0), |x, y| x + 1000.0 * y);
        let n = 2 * DEMI_MAILLES + 1;
        let lire = |i: usize, j: usize| {
            let k = (j * n + i) * 4;
            let d = img.data.as_ref().map(|d| d[k..k + 4].to_vec());
            f32::from_le_bytes(d.and_then(|d| d.try_into().ok()).unwrap_or_default())
        };
        assert_eq!(lire(DEMI_MAILLES, DEMI_MAILLES), 0.0);
        assert_eq!(lire(DEMI_MAILLES + 1, DEMI_MAILLES), 16.0);
        assert_eq!(lire(DEMI_MAILLES, DEMI_MAILLES + 1), 16_000.0);
    }
}
