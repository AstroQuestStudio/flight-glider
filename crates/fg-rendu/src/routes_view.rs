//! Les routes et chemins de l'IGN en volume : des rubans posés sur le maillage du sol, construits autour de la caméra, et
//! peints par `route.wesl` (enrobé, gravier, ornières, marquage) sans aucune texture. Au-delà, la photo aérienne les
//! montre seule.

use std::collections::HashMap;

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use fg_sim::fg_base::{DVec3, Ground};
use fg_sim::fg_zone::sols::{Nature, Route};

use crate::{
    RenderOrigin, TerrainSeed, airfield_view::AirfieldProp, terrain::hauteur_maillage, to_render,
};

/// Distance (m), hauteur comprise, jusqu'à laquelle les rubans sont construits, et marge avant de les retirer.
const PORTEE_M: f64 = 2_500.0;
const MARGE_M: f64 = 300.0;
const CASE_M: f64 = 500.0;
/// Au premier chargement (ou après un saut), tout ce qui est plus près est construit d'un coup ; le reste suit.
const PROCHE_M: f64 = 900.0;
/// Cases construites par image ensuite.
const PAR_IMAGE: usize = 3;
/// Espacement des points le long d'une route (m).
const PAS_M: f64 = 3.0;

/// Les routes lues pour le terrain.
#[derive(Resource)]
pub struct RoutesData(pub Vec<Route>);

/// Un morceau de route dans une case : points avec leur abscisse le long de la route.
struct Morceau {
    route: usize,
    points: Vec<([f64; 2], f64)>,
}

#[derive(Resource)]
pub struct Chaussees {
    a_poser: HashMap<(i64, i64), Vec<Morceau>>,
    posees: HashMap<(i64, i64), Option<Entity>>,
    matiere: Handle<Chaussee>,
}

/// Le matériau standard (lumière, ombres reçues, brume) habillé par `route.wesl`.
pub type Chaussee = ExtendedMaterial<StandardMaterial, Revetement>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Revetement {
    /// x : force des matières ; le reste est libre.
    #[uniform(100)]
    pub reglage: Vec4,
}

impl MaterialExtension for Revetement {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/route.wesl".into()
    }

    // Le shader découpe les bords : la pré-passe de profondeur trouerait le sol.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "route.wesl");
    app.add_plugins(MaterialPlugin::<Chaussee>::default());
}

/// Découpe chaque route en points espacés de [`PAS_M`] et les range par case : un morceau par passage dans la case.
fn decouper(routes: &[Route]) -> HashMap<(i64, i64), Vec<Morceau>> {
    let case = |p: [f64; 2]| {
        (
            (p[0] / CASE_M).floor() as i64,
            (p[1] / CASE_M).floor() as i64,
        )
    };
    let mut cases: HashMap<(i64, i64), Vec<Morceau>> = HashMap::new();
    for (i, r) in routes.iter().enumerate() {
        let mut suite = vec![(r.points[0], 0.0)];
        let mut s = 0.0;
        for w in r.points.windows(2) {
            let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            let n = (l / PAS_M).ceil().max(1.0) as usize;
            for k in 1..=n {
                let t = k as f64 / n as f64;
                suite.push((
                    [
                        w[0][0] + (w[1][0] - w[0][0]) * t,
                        w[0][1] + (w[1][1] - w[0][1]) * t,
                    ],
                    s + l * t,
                ));
            }
            s += l;
        }
        let milieu = |a: [f64; 2], b: [f64; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let mut courant: Option<((i64, i64), Vec<([f64; 2], f64)>)> = None;
        for w in suite.windows(2) {
            let c = case(milieu(w[0].0, w[1].0));
            match &mut courant {
                Some((ici, pts)) if *ici == c => pts.push(w[1]),
                _ => {
                    if let Some((ici, points)) = courant.take() {
                        cases
                            .entry(ici)
                            .or_default()
                            .push(Morceau { route: i, points });
                    }
                    courant = Some((c, vec![w[0], w[1]]));
                }
            }
        }
        if let Some((ici, points)) = courant {
            cases
                .entry(ici)
                .or_default()
                .push(Morceau { route: i, points });
        }
    }
    cases
}

/// Cases à construire, les plus proches d'abord (à égalité, par coordonnées) : celles à moins de [`PROCHE_M`] si rien
/// n'est encore posé de près, sinon [`PAR_IMAGE`] au plus. Seul le voisinage de la caméra est sondé (au plus 121 clés),
/// quelle que soit la taille du secteur.
fn a_construire(
    existe: impl Fn(&(i64, i64)) -> bool,
    posee: impl Fn(&(i64, i64)) -> bool,
    cam: [f64; 2],
    haut: f64,
) -> Vec<(i64, i64)> {
    let ici = (
        (cam[0] / CASE_M).floor() as i64,
        (cam[1] / CASE_M).floor() as i64,
    );
    let rayon = (PORTEE_M / CASE_M).ceil() as i64;
    let mut manquantes: Vec<(f64, (i64, i64))> = Vec::new();
    let mut proche_posee = false;
    for di in -rayon..=rayon {
        for dj in -rayon..=rayon {
            let c = (ici.0 + di, ici.1 + dj);
            if !existe(&c) {
                continue;
            }
            let d = distance(c, cam, haut);
            if posee(&c) {
                proche_posee |= d < PROCHE_M;
            } else if d < PORTEE_M {
                manquantes.push((d, c));
            }
        }
    }
    manquantes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let de_pres = manquantes.partition_point(|m| m.0 < PROCHE_M);
    let budget = if proche_posee {
        PAR_IMAGE
    } else {
        de_pres.max(PAR_IMAGE)
    };
    manquantes.into_iter().take(budget).map(|m| m.1).collect()
}

fn centre(c: (i64, i64)) -> [f64; 2] {
    [(c.0 as f64 + 0.5) * CASE_M, (c.1 as f64 + 0.5) * CASE_M]
}

/// Distance (m) de la caméra, à `haut` mètres du sol, au centre d'une case.
fn distance(c: (i64, i64), cam: [f64; 2], haut: f64) -> f64 {
    let [x, y] = centre(c);
    (x - cam[0]).hypot(y - cam[1]).hypot(haut)
}

/// Accotement ajouté de chaque côté de la chaussée (m).
fn accotement(n: Nature) -> f64 {
    match n {
        Nature::Asphalte => 0.7,
        Nature::Gravier => 0.3,
        Nature::Chemin | Nature::Sentier => 0.0,
    }
}

#[derive(Default)]
struct Ruban {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Ruban {
    /// Ajoute un morceau : trois points en travers (bords des accotements et axe ; le shader tire tout de l'écart à
    /// l'axe), coordonnées (écart à l'axe, abscisse) en mètres ; la couleur de sommet porte la demi-largeur, la nature et le marquage.
    fn ajouter(&mut self, r: &Route, m: &Morceau, centre: [f64; 2], sol: &dyn Ground) {
        const K: u32 = 3;
        let demi = r.demi;
        let bord = demi + accotement(r.nature);
        // Les routes larges passent au-dessus des étroites aux carrefours.
        let au_dessus = 0.05
            + 0.012 * demi.min(5.0)
            + if r.nature == Nature::Asphalte {
                0.02
            } else {
                0.0
            };
        let code = [
            demi as f32,
            r.nature as u8 as f32,
            r.marquage as u8 as f32,
            1.0,
        ];
        let debut = self.pos.len() as u32;
        let n = m.points.len();
        for (i, &(p, s)) in m.points.iter().enumerate() {
            let (a, b) = (
                m.points[i.saturating_sub(1)].0,
                m.points[(i + 1).min(n - 1)].0,
            );
            let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
            let gauche = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
            for ecart in [-bord, 0.0, bord] {
                let (x, y) = (p[0] + gauche[0] * ecart, p[1] + gauche[1] * ecart);
                let z = hauteur_maillage(sol, x, y);
                let pente_x = hauteur_maillage(sol, x + 2.0, y) - z;
                let pente_y = hauteur_maillage(sol, x, y + 2.0) - z;
                let nor = Vec3::new(-pente_x as f32, 2.0, pente_y as f32).normalize();
                self.pos.push([
                    (x - centre[0]) as f32,
                    (z + au_dessus) as f32,
                    -(y - centre[1]) as f32,
                ]);
                self.nor.push(nor.to_array());
                self.uv.push([ecart as f32, s as f32]);
                self.col.push(code);
            }
        }
        for i in 0..n as u32 - 1 {
            for k in 0..K - 1 {
                let a = debut + i * K + k;
                self.idx.extend([a, a + K, a + K + 1, a, a + K + 1, a + 1]);
            }
        }
    }

    fn maillage(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
        .with_inserted_indices(Indices::U32(self.idx))
    }
}

pub fn setup(
    mut commands: Commands,
    data: Option<Res<RoutesData>>,
    mut matieres: ResMut<Assets<Chaussee>>,
) {
    let Some(data) = data else { return };
    if data.0.is_empty() {
        return;
    }
    eprintln!("routes : {} tronçons — source : IGN, BD TOPO", data.0.len());
    commands.insert_resource(Chaussees {
        a_poser: decouper(&data.0),
        posees: HashMap::new(),
        matiere: matieres.add(Chaussee {
            base: StandardMaterial {
                perceptual_roughness: 0.92,
                reflectance: 0.3,
                depth_bias: 8.0,
                ..default()
            },
            extension: Revetement {
                reglage: Vec4::new(1.0, 0.0, 0.0, 0.0),
            },
        }),
    });
}

/// Construit les cases proches (toutes d'un coup à l'arrivée, puis deux par image) et retire les lointaines.
pub fn autour(
    mut commands: Commands,
    chaussees: Option<ResMut<Chaussees>>,
    data: Option<Res<RoutesData>>,
    mut meshes: ResMut<Assets<Mesh>>,
    cam: Res<crate::CameraSim>,
    ts: Option<Res<TerrainSeed>>,
    origin: Res<RenderOrigin>,
) {
    let (Some(mut ch), Some(data), Some(ts)) = (chaussees, data, ts) else {
        return;
    };
    let sol = ts.ground.as_ref();
    let haut = cam.pos.z - sol.height(cam.pos.x, cam.pos.y);
    let ici = [cam.pos.x, cam.pos.y];
    let loin: Vec<_> = ch
        .posees
        .keys()
        .copied()
        .filter(|&c| distance(c, ici, haut) > PORTEE_M + MARGE_M)
        .collect();
    for c in loin {
        if let Some(e) = ch.posees.remove(&c).flatten() {
            commands.entity(e).try_despawn();
        }
    }
    let manquantes = a_construire(
        |c| ch.a_poser.contains_key(c),
        |c| ch.posees.contains_key(c),
        ici,
        haut,
    );
    for c in manquantes {
        let [x, y] = centre(c);
        let mut ruban = Ruban::default();
        for m in &ch.a_poser[&c] {
            ruban.ajouter(&data.0[m.route], m, [x, y], sol);
        }
        let local_pos = DVec3::new(x, y, 0.0);
        let entite = (!ruban.idx.is_empty()).then(|| {
            commands
                .spawn((
                    Mesh3d(meshes.add(ruban.maillage())),
                    MeshMaterial3d(ch.matiere.clone()),
                    Transform::from_translation(to_render(local_pos, origin.0)),
                    AirfieldProp { local_pos },
                    NotShadowCaster,
                ))
                .id()
        });
        ch.posees.insert(c, entite);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_sim::fg_zone::sols::Marquage;

    fn route() -> Route {
        Route {
            nature: Nature::Asphalte,
            demi: 3.0,
            marquage: Marquage::Axe,
            points: vec![[10.0, 10.0], [1_210.0, 10.0]],
        }
    }

    #[test]
    fn une_route_est_decoupee_par_case_sans_trou() {
        let cases = decouper(&[route()]);
        assert_eq!(cases.len(), 3);
        let mut bornes: Vec<(f64, f64)> = cases
            .values()
            .flatten()
            .map(|m| (m.points[0].1, m.points[m.points.len() - 1].1))
            .collect();
        bornes.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(bornes[0].0, 0.0);
        for w in bornes.windows(2) {
            assert!((w[0].1 - w[1].0).abs() < 1e-9, "{bornes:?}");
        }
        assert!((bornes[2].1 - 1_200.0).abs() < 1e-9);
    }

    #[test]
    fn le_ruban_regarde_vers_le_haut_et_couvre_la_largeur() {
        struct Plat;
        impl Ground for Plat {
            fn height(&self, _: f64, _: f64) -> f64 {
                5.0
            }
        }
        let r = route();
        let m = Morceau {
            route: 0,
            points: vec![([0.0, 0.0], 0.0), ([3.0, 0.0], 3.0)],
        };
        let mut ruban = Ruban::default();
        ruban.ajouter(&r, &m, [0.0, 0.0], &Plat);
        assert_eq!(ruban.pos.len(), 6);
        for t in ruban.idx.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(ruban.pos[t[k] as usize]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
        let largeur = ruban.pos.iter().map(|p| p[2].abs()).fold(0.0, f32::max);
        assert!((largeur - 3.7).abs() < 1e-5);
    }
    #[test]
    fn le_voisinage_sonde_donne_les_memes_cases_que_le_balayage_complet() {
        // Secteur clairsemé de 40 × 40 cases ; caméra à diverses places et hauteurs.
        let existe = |c: &(i64, i64)| {
            c.0.abs() <= 20 && c.1.abs() <= 20 && (c.0 * 31 + c.1 * 17).rem_euclid(3) != 0
        };
        for &(x, y, haut) in &[
            (0.0, 0.0, 10.0),
            (-4_321.0, 977.0, 600.0),
            (250.0, -250.0, 2_400.0),
            (9_900.0, 9_900.0, 0.0),
            (0.0, 0.0, 2_600.0),
        ] {
            let mut tout: Vec<(f64, (i64, i64))> = (-20..=20)
                .flat_map(|i| (-20..=20).map(move |j| (i, j)))
                .filter(existe)
                .map(|c| (distance(c, [x, y], haut), c))
                .filter(|m| m.0 < PORTEE_M)
                .collect();
            tout.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let prises = a_construire(existe, |_| false, [x, y], haut);
            let voulu: Vec<_> = tout.iter().take(prises.len()).map(|m| m.1).collect();
            assert_eq!(prises, voulu);
            assert_eq!(prises.is_empty(), tout.is_empty());
            // Tout ce qui est proche part dès la première image.
            assert!(prises.len() >= tout.iter().filter(|m| m.0 < PROCHE_M).count());
        }
    }

    #[test]
    fn une_fois_le_proche_pose_la_construction_est_etalee() {
        let prises = a_construire(|_| true, |c| *c == (0, 0), [250.0, 250.0], 0.0);
        assert_eq!(prises.len(), PAR_IMAGE);
        assert!(!prises.contains(&(0, 0)));
    }
}
