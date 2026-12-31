//! Cockpit : intérieur chargé depuis `assets/models/cockpit.glb` et `pilote.glb` (générés par `tools/blender`, génériques et
//! provisoires, pas ceux d'un planeur réel), **tête du pilote réglable**, vue « **décor seul** » (sans cockpit ni planeur,
//! pour ceux qui ont un cockpit réel et ne veulent que le paysage), **fil de laine** animé par le dérapage, et animation du
//! manche, du palonnier et des leviers d'après les commandes réellement appliquées.
//!
//! Sans les fichiers `.glb` le simulateur vole quand même : la vue cockpit n'a alors que le fil de laine et les ailes.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
    Clock,
    scene::{CamMode, GliderRoot},
};
use fg_avionique::yaw_string::YawStringFilter;

/// Point d'œil du pilote par défaut, dans le repère du modèle du planeur (x droite, y haut, z arrière ; nez vers −Z).
pub const EYE: Vec3 = Vec3::new(0.0, 0.42, -0.9);
/// Fichier où le réglage de la tête est sauvegardé.
pub const HEAD_FILE: &str = "config/cockpit.txt";
/// Vitesse (m/s) du déplacement de la tête quand une touche du pavé numérique est tenue.
const HEAD_SPEED: f32 = 0.15;
/// Limites (m) du déplacement de la tête autour du point d'œil par défaut.
const HEAD_LIMIT: Vec3 = Vec3::new(0.25, 0.20, 0.30);

/// Action déclenchée par un clic dans le cockpit 3D (NG-12 : unifiée avec clavier et manette).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CockpitClickAction {
    ReleaseTow,
    AirbrakeStep,
    ToggleGear,
    FlapsStep,
    TowReady,
    ToggleSeat,
    TogglePureHud,
    LxZoomNext,
    QnhStep,
    McStep,
    ToggleMaster,
    SwapRadioFreq,
}

/// Zone cliquable 3D attachée à un levier, poignée ou instrument du cockpit.
#[derive(Component, Clone, Copy, Debug)]
pub struct ClickableControl {
    pub action: CockpitClickAction,
    pub radius_m: f32,
    pub label_fr: &'static str,
}

/// Contrôle cockpit actuellement survolé par la souris (NG-12).
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct HoveredCockpitControl {
    pub action: Option<CockpitClickAction>,
    pub label: Option<&'static str>,
}

/// Intersection rayon-sphère pure (retourne la distance `t >= 0` la plus proche).
pub fn ray_sphere_hit(ray: Ray3d, center: Vec3, radius: f32) -> Option<f32> {
    if radius <= 0.0 || !ray.origin.is_finite() || !center.is_finite() {
        return None;
    }
    let dir = ray.direction.as_vec3();
    let oc = ray.origin - center;
    let b = oc.dot(dir);
    let c = oc.length_squared() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let t0 = -b - sqrt_d;
    if t0 >= 0.0 {
        Some(t0)
    } else {
        let t1 = -b + sqrt_d;
        (t1 >= 0.0).then_some(t1)
    }
}

/// Place occupée dans un planeur biplace (NG-05 ASK 21 : bascule avant / instructeur arrière par `F8`).
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CockpitSeat {
    #[default]
    Front,
    Rear,
}

impl CockpitSeat {
    pub fn toggle(self) -> Self {
        match self {
            Self::Front => Self::Rear,
            Self::Rear => Self::Front,
        }
    }

    pub fn offset(self) -> Vec3 {
        match self {
            Self::Front => Vec3::ZERO,
            Self::Rear => Vec3::new(0.0, 0.10, 1.05),
        }
    }
}

/// Déplacement de la tête du pilote par rapport au point d'œil par défaut (m, repère du planeur).
#[derive(Resource, Clone, Copy, Debug, PartialEq, Default)]
pub struct Head(pub Vec3);

impl Head {
    /// Lit `config/cockpit.txt` (`x=…`, `y=…`, `z=…`, en mètres) ; valeurs illisibles ou non finies ignorées, bornées.
    pub fn from_text(text: &str) -> Self {
        let mut v = Vec3::ZERO;
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, val)) = line.split_once('=') else {
                continue;
            };
            let Ok(x) = val.trim().replace(',', ".").parse::<f32>() else {
                continue;
            };
            if !x.is_finite() {
                continue;
            }
            match k.trim() {
                "x" => v.x = x,
                "y" => v.y = x,
                "z" => v.z = x,
                _ => {}
            }
        }
        Self(v.clamp(-HEAD_LIMIT, HEAD_LIMIT))
    }

    pub fn to_text(self) -> String {
        format!(
            "# Position de la tête du pilote par rapport au point d'œil par défaut (m ; x droite, y haut, z arrière).\n# Pavé numérique en vol : 4/6 gauche-droite, 8/2 avant-arrière, 9/3 haut-bas, 5 remise à zéro.\nx={}\ny={}\nz={}\n",
            self.0.x, self.0.y, self.0.z
        )
    }

    pub fn load() -> Self {
        std::fs::read_to_string(HEAD_FILE)
            .map(|t| Self::from_text(&t))
            .unwrap_or_default()
    }

    pub fn save(self) {
        if std::fs::create_dir_all("config").is_ok() {
            let _ = std::fs::write(HEAD_FILE, self.to_text());
        }
    }

    /// Position de l'œil dans le repère du planeur.
    pub fn eye(self) -> Vec3 {
        EYE + self.0
    }
}

/// Direction du regard par rapport à l'avant du planeur (degrés) : lacet (positif vers la droite) et tangage (positif vers le
/// haut). Clic droit maintenu + souris pour regarder autour, clic du milieu pour revenir devant ; `--regard lacet tangage`
/// fixe la valeur de départ. Le futur suivi de tête (OpenTrack, TrackIR) écrira ici.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct HeadLook {
    pub yaw_deg: f32,
    pub pitch_deg: f32,
}

/// Tangage du regard de repos (degrés) : un pilote regarde l'horizon les yeux un peu baissés, ce qui lui garde le tableau
/// de bord, les rebords du poste et le cadre de la verrière dans le champ.
pub const REGARD_REPOS_DEG: f32 = -10.0;

impl Default for HeadLook {
    fn default() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: REGARD_REPOS_DEG,
        }
    }
}

impl HeadLook {
    /// Rotation du regard dans le repère du planeur (le regard de repos est vers −Z).
    pub fn rotation(self) -> Quat {
        Quat::from_euler(
            EulerRot::YXZ,
            -self.yaw_deg.to_radians(),
            self.pitch_deg.to_radians(),
            0.0,
        )
    }
}

/// Maillages extérieurs du planeur qui cacheraient le cockpit (fuselage, verrière extérieure) : masqués en vue cockpit.
#[derive(Component)]
pub struct ExteriorBody;

#[derive(Component)]
pub struct CockpitRoot;

/// Présent quand le cockpit vient d'un modèle fidèle au type : l'extérieur reste alors visible du poste (ailes, nez), et le
/// cockpit se voit du dehors par la verrière ouverte.
#[derive(Resource)]
pub struct CockpitFidele;

/// Points d'œil des pilotes assis déclarés par le modèle (repère du planeur).
#[derive(Resource)]
pub struct OeilCockpit {
    pub avant: Vec3,
    pub arriere: Option<Vec3>,
}

impl OeilCockpit {
    /// Œil au siège demandé ; un monoplace n'a que l'avant.
    pub fn pour(&self, siege: CockpitSeat) -> Vec3 {
        match siege {
            CockpitSeat::Rear => self.arriere.unwrap_or(self.avant),
            CockpitSeat::Front => self.avant,
        }
    }
}

/// Point de collage du fil de laine sur la verrière du type (repère du planeur).
#[derive(Resource)]
pub struct AncrageFil(pub Vec3);

/// Dessus de la verrière à la verticale du point `(0, z)` : le verre a peu de sommets près de l'axe, on traverse ses
/// triangles.
pub fn dessus_verriere(ac: &crate::ac3d::GliderAcMeshes, z: f32) -> Option<Vec3> {
    let fixe = ac.canopy.as_ref().map(|m| (m, Vec3::ZERO));
    let mobiles = ac
        .articulated
        .iter()
        .filter(|p| p.role.est_verriere() && p.material == crate::ac3d::AcMaterialKind::Canopy)
        .map(|p| (&p.mesh, p.pivot));
    fixe.into_iter()
        .chain(mobiles)
        .chain(crate::mobiles::verrieres(&ac.mobiles))
        .filter_map(|(mesh, pivot)| {
            let y = hauteur_en(mesh, Vec2::new(-pivot.x, z - pivot.z))?;
            Some(y + pivot.y)
        })
        .max_by(f32::total_cmp)
        .map(|y| Vec3::new(0.0, y, z))
}

/// Hauteur la plus grande du maillage à la verticale de `(x, z)`.
fn hauteur_en(mesh: &Mesh, point: Vec2) -> Option<f32> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let indices: Vec<usize> = mesh.indices()?.iter().collect();
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|tri| {
            let [a, b, c] = tri.map(|k| Vec3::from(positions[k]));
            let plan = |v: Vec3| Vec2::new(v.x, v.z);
            let (ab, ac, ap) = (plan(b) - plan(a), plan(c) - plan(a), point - plan(a));
            let det = ab.perp_dot(ac);
            if det.abs() < 1e-9 {
                return None;
            }
            let (u, v) = (ap.perp_dot(ac) / det, ab.perp_dot(ap) / det);
            let dedans = u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001;
            dedans.then_some(a.y + u * (b.y - a.y) + v * (c.y - a.y))
        })
        .max_by(f32::total_cmp)
}

/// La garniture extérieure laisse la place au cockpit détaillé ; les pilotes ne se voient ni à l'arrêt ni de leur poste.
pub fn visibilite_zones(
    mode: Res<CamMode>,
    fidele: Option<Res<CockpitFidele>>,
    a_pied: Option<Res<crate::a_pied::APied>>,
    mut parties: Query<(&crate::ac3d::Zone, &mut Visibility)>,
) {
    let au_poste = *mode == CamMode::Cockpit;
    let debout = a_pied.is_some_and(|a| a.au_sol());
    let fidele = fidele.is_some();
    for (zone, mut v) in &mut parties {
        let cachee = match zone {
            crate::ac3d::Zone::Coque => continue,
            crate::ac3d::Zone::Habitacle => au_poste || (fidele && debout),
            crate::ac3d::Zone::Pilote => au_poste || debout,
        };
        let voulue = if cachee {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        v.set_if_neq(voulue);
    }
}

/// Cockpit fidèle du type, s'il existe : mêmes repère et échelle que le modèle extérieur.
fn installer_cockpit_fidele(
    kind: crate::menu_data::GliderKind,
    root: Entity,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> bool {
    let chemin = crate::ac3d::glider_cockpit_path(kind);
    let Some(modele) = crate::glb_aircraft::read_asset_bytes(&chemin)
        .and_then(|octets| crate::glb_scene::lire(&octets, images))
    else {
        return false;
    };
    let exterieur = crate::ac3d::load_glider_ac(kind);
    let echelle = exterieur.as_ref().map_or(1.0, |m| m.echelle);
    let avant_oeil = modele.position("eye_front");
    if let Some(avant) = avant_oeil {
        commands.insert_resource(OeilCockpit {
            avant: avant * echelle,
            arriere: modele.position("eye_rear").map(|p| p * echelle),
        });
        // Le fil de laine se colle sur la verrière, devant le pilote.
        if let Some(point) = exterieur
            .as_ref()
            .and_then(|ac| dessus_verriere(ac, avant.z * echelle - 0.85))
        {
            commands.insert_resource(AncrageFil(point + Vec3::Y * 0.006));
        }
    }
    let base = commands
        .spawn((
            Transform::from_scale(Vec3::splat(echelle)),
            Visibility::Hidden,
            CockpitRoot,
            ChildOf(root),
        ))
        .id();
    let prises = Prises {
        freins: (modele
            .position("airbrake_lever")
            .zip(modele.course("airbrake_lever")))
        .map(|(p, c)| (p * echelle, c * echelle)),
        largage: (modele
            .position("release_knob")
            .zip(modele.course("release_knob")))
        .map(|(p, c)| (p * echelle, c * echelle)),
        manche: modele.position("stick").map(|p| Manche {
            pivot: p * echelle,
            tangage: modele.rotation("stick").unwrap_or((Vec3::X, 0.0)),
            roulis: modele.rotation("stick_roll").unwrap_or((Vec3::NEG_Z, 0.0)),
        }),
    };
    crate::glb_scene::faire_naitre(commands, base, modele, meshes, materials, |_| {});
    if let Some(avant) = avant_oeil {
        let oeil = avant * echelle;
        installer_corps(oeil, prises, root, commands, meshes, materials, images);
    }
    commands.insert_resource(CockpitFidele);
    true
}

/// Point d'œil dans le repère de `pilote.glb` (nœud `eye`), sur lequel on cale le corps.
const OEIL_DU_CORPS: Vec3 = Vec3::new(0.0, 0.42, -0.90);

/// Le corps du pilote, vu de son poste : en baissant les yeux, on voit sa chemise, ses bras et ses jambes. La tête et les
/// cheveux, qui boucheraient la vue, sont retirés. Modèle générique : sa posture n'est pas ajustée à chaque planeur.
fn installer_corps(
    oeil: Vec3,
    prises: Prises,
    root: Entity,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    let Some(mut corps) = crate::glb_aircraft::read_asset_bytes("assets/models/pilote.glb")
        .and_then(|octets| crate::glb_scene::lire(&octets, images))
    else {
        return;
    };
    sans_tete(&mut corps.noeuds);
    // Les bras tiennent des commandes qui bougent : on les détache pour les plier soi-même.
    let bras: Vec<_> = [Cote::Gauche, Cote::Droit]
        .into_iter()
        .filter_map(|cote| {
            detacher(&mut corps.noeuds, cote.noms()[0], Vec3::ZERO).map(|b| (cote, b))
        })
        .collect();
    let origine = oeil - OEIL_DU_CORPS;
    let base = commands
        .spawn((
            Transform::from_translation(origine),
            Visibility::Hidden,
            PilotRoot,
            ChildOf(root),
        ))
        .id();
    let materiaux = corps.materiaux.clone();
    crate::glb_scene::faire_naitre(commands, base, corps, meshes, materials, |_| {});
    let prises = prises.depuis(origine);
    for (cote, (mut haut, parent)) in bras {
        let [_, nom_bas, nom_main] = cote.noms();
        let Some((mut bas, _)) = detacher(&mut haut.enfants, nom_bas, Vec3::ZERO) else {
            continue;
        };
        let Some((mut main, _)) = detacher(&mut bas.enfants, nom_main, Vec3::ZERO) else {
            continue;
        };
        let epaule = parent + haut.transform.translation;
        let (os_haut, os_bas) = (bas.transform.translation, main.transform.translation);
        let e_haut = commands
            .spawn((
                Transform::from_translation(epaule),
                Visibility::default(),
                ChildOf(base),
            ))
            .id();
        let e_bas = commands
            .spawn((
                Transform::from_translation(os_haut),
                Visibility::default(),
                ChildOf(e_haut),
            ))
            .id();
        commands.entity(e_haut).insert(Bras {
            cote,
            epaule,
            haut: os_haut,
            bas: os_bas,
            prises,
            avant_bras: e_bas,
        });
        main.transform.translation = os_bas;
        haut.transform = Transform::IDENTITY;
        bas.transform = Transform::IDENTITY;
        for (noeud, pere) in [(haut, e_haut), (bas, e_bas), (main, e_bas)] {
            let modele = crate::glb_scene::Modele {
                noeuds: vec![noeud],
                materiaux: materiaux.clone(),
            };
            crate::glb_scene::faire_naitre(commands, pere, modele, meshes, materials, |_| {});
        }
    }
}

fn sans_tete(noeuds: &mut Vec<crate::glb_scene::Noeud>) {
    noeuds.retain(|n| n.nom != "head" && n.nom != "hair");
    for n in noeuds {
        sans_tete(&mut n.enfants);
    }
}

/// Retire de l'arbre le premier nœud nommé `nom`, avec la position de son parent (les nœuds de `pilote.glb` n'ont pas
/// de rotation : les positions s'additionnent).
fn detacher(
    noeuds: &mut Vec<crate::glb_scene::Noeud>,
    nom: &str,
    parent: Vec3,
) -> Option<(crate::glb_scene::Noeud, Vec3)> {
    if let Some(i) = noeuds.iter().position(|n| n.nom == nom) {
        return Some((noeuds.remove(i), parent));
    }
    noeuds
        .iter_mut()
        .find_map(|n| detacher(&mut n.enfants, nom, parent + n.transform.translation))
}

/// Main gauche au repos, sur la cuisse (repère de `pilote.glb`), et vecteurs du poignet au creux de chaque main.
const MAIN_SUR_LA_CUISSE: Vec3 = Vec3::new(-0.13, -0.07, -1.27);
const PRISE_GAUCHE: Vec3 = Vec3::new(0.008, -0.04, -0.064);
const PRISE_DROITE: Vec3 = Vec3::new(-0.032, -0.03, -0.068);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cote {
    Gauche,
    Droit,
}

impl Cote {
    /// Nœuds du bras, de l'avant-bras et de la main dans `pilote.glb`.
    fn noms(self) -> [&'static str; 3] {
        match self {
            Self::Gauche => ["arm_left_upper", "arm_left_lower", "hand_left"],
            Self::Droit => ["arm_right_upper", "arm_right_lower", "hand_right"],
        }
    }
}

/// Ce que les mains tiennent : poignée d'aérofreins et boule de largage (position au repos, course), manche.
#[derive(Clone, Copy, Default)]
struct Prises {
    freins: Option<(Vec3, Vec3)>,
    largage: Option<(Vec3, Vec3)>,
    manche: Option<Manche>,
}

#[derive(Clone, Copy)]
struct Manche {
    pivot: Vec3,
    /// Axe et course (radians) en profondeur puis en roulis.
    tangage: (Vec3, f32),
    roulis: (Vec3, f32),
}

impl Prises {
    /// Les mêmes, dans le repère du corps.
    fn depuis(mut self, origine: Vec3) -> Self {
        for p in [&mut self.freins, &mut self.largage].into_iter().flatten() {
            p.0 -= origine;
        }
        if let Some(m) = &mut self.manche {
            m.pivot -= origine;
        }
        self
    }
}

/// Un bras du corps : épaule, os du bras et de l'avant-bras au repos, et ce que sa main peut tenir.
#[derive(Component, Clone, Copy)]
pub struct Bras {
    cote: Cote,
    epaule: Vec3,
    haut: Vec3,
    bas: Vec3,
    prises: Prises,
    avant_bras: Entity,
}

/// Rotations du bras et de l'avant-bras (relative au bras) qui amènent le poignet sur `cible`, coude vers
/// `coude_vers`. Hors de portée, le bras se tend vers la cible.
fn plier(epaule: Vec3, haut: Vec3, bas: Vec3, cible: Vec3, coude_vers: Vec3) -> (Quat, Quat) {
    let (a, b) = (haut.length(), bas.length());
    let d = cible - epaule;
    let l = d.length().clamp((a - b).abs() + 0.01, a + b - 0.002);
    let axe = d.normalize_or(Vec3::NEG_Z);
    let travers = (coude_vers - axe * coude_vers.dot(axe)).normalize_or(Vec3::NEG_X);
    let cos = ((a * a + l * l - b * b) / (2.0 * a * l)).clamp(-1.0, 1.0);
    let coude = axe * (a * cos) + travers * (a * (1.0 - cos * cos).sqrt());
    let q_haut = Quat::from_rotation_arc(haut / a, coude / a);
    let avant = (axe * l - coude).normalize_or(axe);
    let q_bas = Quat::from_rotation_arc(bas / b, q_haut.inverse() * avant);
    (q_haut, q_bas)
}

/// La main droite suit le manche. La gauche repose sur la cuisse, prend la poignée d'aérofreins dès qu'ils sortent, et
/// va à la boule de largage quand on la tire.
pub fn bras_du_pilote(
    clock: Res<crate::Clock>,
    time: Res<Time>,
    mut aux_freins: Local<f32>,
    mut au_largage: Local<f32>,
    bras: Query<(Entity, &Bras)>,
    mut tr: Query<&mut Transform>,
) {
    let c = clock.cur.controls;
    let pas = 4.0 * time.delta_secs();
    let vers = |etat: &mut f32, oui: bool| {
        *etat += (f32::from(u8::from(oui)) - *etat).clamp(-pas, pas);
    };
    vers(&mut aux_freins, c.airbrake > 0.02);
    vers(&mut au_largage, c.release > 0.05);
    for (e, b) in &bras {
        let (prise, main, coude) = match b.cote {
            Cote::Droit => {
                // Le poing garde sa place sur la poignée : il tourne avec le manche autour de son pivot.
                let repos = b.epaule + b.haut + b.bas + PRISE_DROITE;
                let main = b.prises.manche.map_or(repos, |m| {
                    let q = Quat::from_axis_angle(m.roulis.0, m.roulis.1 * c.roll as f32)
                        * Quat::from_axis_angle(m.tangage.0, m.tangage.1 * c.pitch as f32);
                    m.pivot + q * (repos - m.pivot)
                });
                (PRISE_DROITE, main, Vec3::new(0.45, -1.0, 0.1))
            }
            Cote::Gauche => {
                let tenir = |p: Option<(Vec3, Vec3)>, x: f64| {
                    p.map_or(MAIN_SUR_LA_CUISSE, |(p, course)| p + course * x as f32)
                };
                let main = MAIN_SUR_LA_CUISSE
                    .lerp(tenir(b.prises.freins, c.airbrake), *aux_freins)
                    .lerp(tenir(b.prises.largage, c.release), *au_largage);
                (PRISE_GAUCHE, main, Vec3::new(-0.45, -1.0, 0.1))
            }
        };
        // Hors de portée, le pilote avance l'épaule (de 25 cm au plus), comme pour atteindre la boule de largage.
        let vers_main = main - prise - b.epaule;
        let manque =
            (vers_main.length() - b.haut.length() - b.bas.length() + 0.01).clamp(0.0, 0.25);
        let epaule = b.epaule + vers_main.normalize_or_zero() * manque;
        let (q_haut, q_bas) = plier(epaule, b.haut, b.bas, main - prise, coude);
        if let Ok(mut t) = tr.get_mut(e) {
            t.translation = epaule;
            t.rotation = q_haut;
        }
        if let Ok(mut t) = tr.get_mut(b.avant_bras) {
            t.rotation = q_bas;
        }
    }
}

/// Anime les pièces du cockpit fidèle d'après les commandes, les instruments et la verrière.
pub fn animer_cockpit_fidele(
    clock: Res<crate::Clock>,
    verriere: Option<Res<crate::a_pied::Verriere>>,
    mut pieces: Query<(&crate::glb_scene::Commande, &mut Transform)>,
) {
    let s = &clock.cur;
    let c = s.controls;
    let kmh = s.airspeed as f32 * 3.6;
    let alt = s.pos.z as f32;
    let vario = s.te_vario as f32;
    // Cap compas (0 = nord, sens horaire) à partir du cap du cœur (0 = est, sens trigonométrique).
    let cap = (90.0 - s.heading.to_degrees() as f32).rem_euclid(360.0);
    // Taux de virage d'après l'inclinaison, en « taux standard » (3 degrés par seconde).
    let virage = (9.81 * (s.bank as f32).tan() / (s.airspeed as f32).max(12.0)).to_degrees() / 3.0;
    let ouverture = verriere.map_or(0.0, |v| v.0);
    for (piece, mut t) in &mut pieces {
        let nom = piece.nom.replace("_rear", "");
        // Aiguilles : la graduation donne l'angle horaire vu du pilote, donc négatif autour de l'axe déclaré.
        let valeur = match nom.as_str() {
            "needle_asi" => Some(kmh),
            "needle_vario" | "needle_vario_elec" => Some(vario),
            "needle_alt" => Some(alt.rem_euclid(1000.0)),
            "needle_alt_km" => Some(alt.rem_euclid(10_000.0)),
            "needle_turn" => Some(virage),
            _ => None,
        };
        if let Some(x) = valeur {
            *t = piece.tourner(-piece.mouvement.graduer(x));
            continue;
        }
        let f = match nom.as_str() {
            "canopy" => ouverture,
            "compass_card" => cap / piece.mouvement.course.max(1.0),
            "stick_roll" => c.roll as f32,
            "stick" => c.pitch as f32,
            "pedal_L" => -c.rudder as f32,
            "pedal_R" => c.rudder as f32,
            "airbrake_lever" => c.airbrake as f32,
            "release_knob" => c.release as f32,
            _ => continue,
        };
        *t = piece.pose(f);
    }
}

#[derive(Component)]
pub struct PilotRoot;

/// Un segment du fil de laine (indice de la base vers l'extrémité).
#[derive(Component)]
pub struct WoolSegment(pub usize);

#[derive(Component)]
pub struct PilotArm {
    pub is_left: bool,
}

const WOOL_SEGMENTS: usize = 8;
const WOOL_SEGMENT_LEN: f32 = 0.032;

/// Nœuds nommés du cockpit retrouvés après le chargement : nom → (entité, rotation de repos, position de repos).
#[derive(Resource, Default)]
pub struct Parts(pub HashMap<String, (Entity, Quat, Vec3)>);

/// Décalage d'assise du cockpit selon le planeur (de l'ASK 21 assis droit à l'ASH 31 allongé).
pub fn seating_offset(kind: crate::menu_data::GliderKind) -> Vec3 {
    let [hauteur, avancee] = kind.fiche().assise;
    Vec3::new(0.0, hauteur, avancee)
}

fn load_carbon_texture(images: &mut Assets<Image>) -> Option<Handle<Image>> {
    let candidates = [
        std::path::PathBuf::from("assets/textures/gen/cockpit_carbone_tableau.jpg"),
        std::path::PathBuf::from("../../assets/textures/gen/cockpit_carbone_tableau.jpg"),
    ];
    let path = candidates.into_iter().find(|p| p.is_file())?;
    let dyn_img = image::open(path).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let img = Image::new(
        bevy::render::render_resource::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        rgba.into_raw(),
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    );
    Some(images.add(img))
}

/// Charge le cockpit et le pilote s'ils existent, crée le fil de laine.
pub fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    args: Res<crate::Args>,
    glider: Query<Entity, With<GliderRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(root) = glider.single() else { return };
    let kind = args.lancement.glider_kind();
    commands.remove_resource::<CockpitFidele>();
    commands.remove_resource::<OeilCockpit>();
    commands.remove_resource::<AncrageFil>();
    let fidele = installer_cockpit_fidele(
        kind,
        root,
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
    );
    if fidele {
    } else if kind == crate::menu_data::GliderKind::Ask21
        && let Some(cockpit_ac) = crate::ac3d::load_ac_raw("assets/models/cockpit/interior.ac")
    {
        let cockpit_offset = seating_offset(kind);
        let shell_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.64, 0.66),
            perceptual_roughness: 0.52,
            ..default()
        });
        let trim_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.14, 0.17, 0.23),
            perceptual_roughness: 0.88,
            ..default()
        });
        let dark_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.09, 0.09, 0.10),
            perceptual_roughness: 0.85,
            ..default()
        });
        let carbon_tex = load_carbon_texture(&mut images);
        let panel_mat = materials.add(StandardMaterial {
            base_color: if carbon_tex.is_some() {
                Color::srgb(0.75, 0.77, 0.80)
            } else {
                Color::srgb(0.10, 0.11, 0.13)
            },
            base_color_texture: carbon_tex,
            perceptual_roughness: 0.45,
            metallic: 0.22,
            ..default()
        });
        let bezel_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.24, 0.26, 0.29),
            perceptual_roughness: 0.35,
            metallic: 0.65,
            ..default()
        });
        let dial_face_mesh = meshes.add(Circle::new(0.036));
        let bezel_mesh = meshes.add(Torus::new(0.036, 0.0035));
        let needle_white = materials.add(StandardMaterial {
            base_color: Color::srgb(0.97, 0.97, 0.97),
            emissive: LinearRgba::rgb(0.15, 0.15, 0.15),
            perceptual_roughness: 0.35,
            ..default()
        });
        let needle_orange = materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.38, 0.12),
            emissive: LinearRgba::rgb(0.22, 0.06, 0.02),
            perceptual_roughness: 0.35,
            ..default()
        });
        let needle_mesh = meshes.add(Cuboid::new(0.004, 0.032, 0.003));
        let short_needle_mesh = meshes.add(Cuboid::new(0.005, 0.022, 0.003));

        commands
            .spawn((
                Transform::from_translation(cockpit_offset),
                Visibility::Hidden,
                CockpitRoot,
                ChildOf(root),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(cockpit_ac.body)),
                    MeshMaterial3d(shell_mat.clone()),
                    Transform::default(),
                ));
                if let Some(m) = cockpit_ac.trim {
                    p.spawn((
                        Mesh3d(meshes.add(m)),
                        MeshMaterial3d(trim_mat.clone()),
                        Transform::default(),
                    ));
                }
                if let Some(m) = cockpit_ac.dark {
                    p.spawn((
                        Mesh3d(meshes.add(m)),
                        MeshMaterial3d(dark_mat.clone()),
                        Transform::default(),
                    ));
                }
                if let Some(panel_ac) = crate::ac3d::load_ac_raw("assets/models/cockpit/panelF.ac")
                {
                    p.spawn((
                        Mesh3d(meshes.add(panel_ac.body)),
                        MeshMaterial3d(panel_mat.clone()),
                        Transform::default(),
                    ));
                    if let Some(m) = panel_ac.dark {
                        p.spawn((
                            Mesh3d(meshes.add(m)),
                            MeshMaterial3d(dark_mat.clone()),
                            Transform::default(),
                        ));
                    }
                }

                // Instruments Winter & compas réels (.ac) montés sur la face avant de panelF (z = -3.30), avec cadrans texturés HD et aiguilles animées.
                let gauges: &[(&str, crate::cockpit_dials::DialKind, Vec3, &[(&str, bool)])] = &[
                    (
                        "assets/models/cockpit/winter-asi-6221.ac",
                        crate::cockpit_dials::DialKind::Asi,
                        Vec3::new(-0.095, 0.68, -3.30),
                        &[("needle_asi", true)],
                    ),
                    (
                        "assets/models/cockpit/winter-4110.ac",
                        crate::cockpit_dials::DialKind::Altimeter,
                        Vec3::new(0.0, 0.68, -3.30),
                        &[("needle_alt_long", true), ("needle_alt_short", false)],
                    ),
                    (
                        "assets/models/cockpit/winter-vario-5stv5.ac",
                        crate::cockpit_dials::DialKind::Vario,
                        Vec3::new(0.095, 0.68, -3.30),
                        &[("needle_vario", true)],
                    ),
                    (
                        "assets/models/cockpit/ball.ac",
                        crate::cockpit_dials::DialKind::Ball,
                        Vec3::new(0.0, 0.59, -3.30),
                        &[],
                    ),
                    (
                        "assets/models/cockpit/57mm_compass.ac",
                        crate::cockpit_dials::DialKind::Compass,
                        Vec3::new(0.0, 0.77, -3.30),
                        &[("needle_compass", true)],
                    ),
                ];
                for (path, dial_kind, pos, needles) in gauges {
                    if let Some(g) = crate::ac3d::load_ac_raw(path) {
                        p.spawn((
                            Mesh3d(meshes.add(g.body)),
                            MeshMaterial3d(dark_mat.clone()),
                            Transform::from_translation(*pos),
                        ));
                        if let Some(m) = g.dark {
                            p.spawn((
                                Mesh3d(meshes.add(m)),
                                MeshMaterial3d(panel_mat.clone()),
                                Transform::from_translation(*pos),
                            ));
                        }
                    }
                    let dial_tex = images.add(crate::cockpit_dials::build_dial_image(*dial_kind));
                    let dial_mat = materials.add(StandardMaterial {
                        base_color: Color::WHITE,
                        base_color_texture: Some(dial_tex.clone()),
                        emissive: LinearRgba::rgb(0.32, 0.32, 0.34),
                        emissive_texture: Some(dial_tex),
                        perceptual_roughness: 0.30,
                        ..default()
                    });
                    p.spawn((
                        Mesh3d(dial_face_mesh.clone()),
                        MeshMaterial3d(dial_mat),
                        Transform::from_translation(*pos + Vec3::new(0.0, 0.0, 0.034)),
                    ));
                    p.spawn((
                        Mesh3d(bezel_mesh.clone()),
                        MeshMaterial3d(bezel_mat.clone()),
                        Transform::from_translation(*pos + Vec3::new(0.0, 0.0, 0.035))
                            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                    ));
                    for (idx, &(n_name, long)) in needles.iter().enumerate() {
                        let mat = if idx == 0 {
                            needle_white.clone()
                        } else {
                            needle_orange.clone()
                        };
                        let m = if long {
                            needle_mesh.clone()
                        } else {
                            short_needle_mesh.clone()
                        };
                        p.spawn((
                            Name::new(n_name),
                            Mesh3d(m),
                            MeshMaterial3d(mat),
                            Transform::from_translation(*pos + Vec3::new(0.0, 0.0, 0.038)),
                        ));
                    }
                }

                // Poignée jaune de largage câble (bas gauche tableau) + levier bleu d'aérofreins (flanc gauche) + manche central.
                let yellow_knob = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.95, 0.78, 0.08),
                    perceptual_roughness: 0.32,
                    ..default()
                });
                let blue_lever = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.12, 0.44, 0.90),
                    perceptual_roughness: 0.35,
                    ..default()
                });
                let red_btn = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.88, 0.14, 0.12),
                    perceptual_roughness: 0.35,
                    ..default()
                });
                p.spawn((
                    Name::new("release_handle"),
                    ClickableControl {
                        action: CockpitClickAction::ReleaseTow,
                        radius_m: 0.048,
                        label_fr: "Poignée jaune · Larguer le câble [Clic / L]",
                    },
                    Mesh3d(meshes.add(Cylinder::new(0.014, 0.048))),
                    MeshMaterial3d(yellow_knob),
                    Transform::from_xyz(-0.15, 0.53, -3.26)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                ));
                p.spawn((
                    Name::new("airbrake_handle"),
                    ClickableControl {
                        action: CockpitClickAction::AirbrakeStep,
                        radius_m: 0.055,
                        label_fr: "Palette bleue · Aérofreins [Clic / Molette / Espace]",
                    },
                    Mesh3d(meshes.add(Sphere::new(0.020))),
                    MeshMaterial3d(blue_lever),
                    Transform::from_xyz(-0.26, 0.46, -2.92),
                ));
                p.spawn((
                    Name::new("stick"),
                    Mesh3d(meshes.add(Cylinder::new(0.016, 0.32))),
                    MeshMaterial3d(dark_mat.clone()),
                    Transform::from_xyz(0.0, 0.38, -2.96)
                        .with_rotation(Quat::from_rotation_x(-0.16)),
                ));
                p.spawn((
                    Name::new("stick_ptt_button"),
                    ClickableControl {
                        action: CockpitClickAction::TowReady,
                        radius_m: 0.036,
                        label_fr: "Bouton manche · Attacher / Prêt départ [Clic / B]",
                    },
                    Mesh3d(meshes.add(Sphere::new(0.011))),
                    MeshMaterial3d(red_btn.clone()),
                    Transform::from_xyz(0.0, 0.54, -2.98),
                ));
                let trim_mat = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.16, 0.72, 0.28),
                    perceptual_roughness: 0.35,
                    ..default()
                });
                p.spawn((
                    Name::new("flap_lever"),
                    ClickableControl {
                        action: CockpitClickAction::FlapsStep,
                        radius_m: 0.045,
                        label_fr: "Manette verte · Volets / Compensateur [Clic / F-G]",
                    },
                    Mesh3d(meshes.add(Sphere::new(0.016))),
                    MeshMaterial3d(trim_mat),
                    Transform::from_xyz(-0.22, 0.48, -3.02),
                ));
                p.spawn((
                    Name::new("gear_lever"),
                    ClickableControl {
                        action: CockpitClickAction::ToggleGear,
                        radius_m: 0.045,
                        label_fr: "Levier noir · Train d'atterrissage [Clic / T]",
                    },
                    Mesh3d(meshes.add(Cylinder::new(0.012, 0.040))),
                    MeshMaterial3d(dark_mat),
                    Transform::from_xyz(0.17, 0.52, -3.25)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                ));
                let placard_mat = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.86, 0.88, 0.90),
                    perceptual_roughness: 0.45,
                    ..default()
                });
                p.spawn((
                    Name::new("cockpit_seat_placard"),
                    ClickableControl {
                        action: CockpitClickAction::ToggleSeat,
                        radius_m: 0.055,
                        label_fr: "Place Avant / Instructeur arrière [Clic / F8]",
                    },
                    Mesh3d(meshes.add(Cuboid::new(0.06, 0.022, 0.008))),
                    MeshMaterial3d(placard_mat.clone()),
                    Transform::from_xyz(-0.11, 0.76, -3.28),
                ));
                p.spawn((
                    Name::new("cockpit_pure_hud_switch"),
                    ClickableControl {
                        action: CockpitClickAction::TogglePureHud,
                        radius_m: 0.055,
                        label_fr: "Vue cockpit pure (sans HUD) [Clic / H]",
                    },
                    Mesh3d(meshes.add(Cuboid::new(0.06, 0.022, 0.008))),
                    MeshMaterial3d(placard_mat.clone()),
                    Transform::from_xyz(0.11, 0.76, -3.28),
                ));
                let knob_mat = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.28, 0.30, 0.34),
                    perceptual_roughness: 0.38,
                    metallic: 0.45,
                    ..default()
                });
                p.spawn((
                    Name::new("qnh_knob"),
                    ClickableControl {
                        action: CockpitClickAction::QnhStep,
                        radius_m: 0.035,
                        label_fr: "Molette QNH altimètre [Clic / Molette hPa]",
                    },
                    Mesh3d(meshes.add(Cylinder::new(0.008, 0.015))),
                    MeshMaterial3d(knob_mat.clone()),
                    Transform::from_xyz(0.035, 0.635, -3.275)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ));
                p.spawn((
                    Name::new("mc_knob"),
                    ClickableControl {
                        action: CockpitClickAction::McStep,
                        radius_m: 0.035,
                        label_fr: "Bague MacCready variomètre [Clic / Molette]",
                    },
                    Mesh3d(meshes.add(Cylinder::new(0.008, 0.015))),
                    MeshMaterial3d(knob_mat),
                    Transform::from_xyz(0.130, 0.635, -3.275)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ));
                p.spawn((
                    Name::new("master_battery_switch"),
                    ClickableControl {
                        action: CockpitClickAction::ToggleMaster,
                        radius_m: 0.038,
                        label_fr: "Interrupteur Batterie Avionique [Clic]",
                    },
                    Mesh3d(meshes.add(Cuboid::new(0.016, 0.024, 0.018))),
                    MeshMaterial3d(red_btn),
                    Transform::from_xyz(0.145, 0.60, -3.275),
                ));
                p.spawn((
                    Name::new("radio_swap_btn"),
                    ClickableControl {
                        action: CockpitClickAction::SwapRadioFreq,
                        radius_m: 0.040,
                        label_fr: "Radio VHF · Basculer fréquence [Clic]",
                    },
                    Mesh3d(meshes.add(Cuboid::new(0.042, 0.022, 0.012))),
                    MeshMaterial3d(placard_mat),
                    Transform::from_xyz(-0.095, 0.59, -3.275),
                ));
            });
    } else {
        let present = |f: &str| std::path::Path::new("assets/models").join(f).exists();
        if present("cockpit.glb") {
            let scene = assets.load("models/cockpit.glb#Scene0");
            commands.spawn((
                WorldAssetRoot(scene),
                Transform::default(),
                Visibility::Hidden,
                CockpitRoot,
                ChildOf(root),
            ));
        }
        if present("pilote.glb") {
            let scene = assets.load("models/pilote.glb#Scene0");
            commands.spawn((
                WorldAssetRoot(scene),
                Transform::default(),
                Visibility::Hidden,
                PilotRoot,
                ChildOf(root),
            ));
        }
    }
    // Avant-bras & gants du pilote animés en vue cockpit (suivi du manche, aérofreins et double à-coup de largage).
    // Un cockpit fidèle a son propre point d'œil : ces bras provisoires, posés pour l'œil générique, viendraient devant les
    // yeux. Ils ne servent donc qu'au cockpit de repli.
    if !fidele {
        let sleeve_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.14, 0.16, 0.21),
            perceptual_roughness: 0.85,
            ..default()
        });
        let glove_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.08, 0.08, 0.09),
            perceptual_roughness: 0.68,
            ..default()
        });
        let arm_mesh = meshes.add(Capsule3d::new(0.032, 0.22));
        let hand_mesh = meshes.add(Sphere::new(0.038));
        for is_left in [false, true] {
            let sx = if is_left { -0.17 } else { 0.07 };
            commands
                .spawn((
                    Transform::from_translation(EYE + Vec3::new(sx, -0.26, -0.24))
                        .with_rotation(Quat::from_rotation_x(1.15)),
                    Visibility::Hidden,
                    PilotRoot,
                    PilotArm { is_left },
                    ChildOf(root),
                ))
                .with_children(|p| {
                    p.spawn((
                        Mesh3d(arm_mesh.clone()),
                        MeshMaterial3d(sleeve_mat.clone()),
                        Transform::default(),
                    ));
                    p.spawn((
                        Mesh3d(hand_mesh.clone()),
                        MeshMaterial3d(glove_mat.clone()),
                        Transform::from_xyz(0.0, 0.13, 0.0),
                    ));
                });
        }
    }
    // Fil de laine : laine rouge, segments fins qui suivent l'écoulement de l'air.
    let wool = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.12, 0.10),
        perceptual_roughness: 0.95,
        ..default()
    });
    let seg = meshes.add(Cuboid::new(0.004, 0.004, WOOL_SEGMENT_LEN));
    for i in 0..WOOL_SEGMENTS {
        commands.spawn((
            Mesh3d(seg.clone()),
            MeshMaterial3d(wool.clone()),
            Transform::from_translation(EYE + Vec3::new(0.0, 0.2, -0.55)),
            Visibility::Hidden,
            WoolSegment(i),
            ChildOf(root),
        ));
    }
    commands.init_resource::<HoveredCockpitControl>();
}

/// Raycast souris sur les commandes cliquables du cockpit (NG-12) : survol, clic gauche et molette.
pub fn interact(
    mode: Res<CamMode>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<crate::scene::MainCamera>>,
    clickables: Query<(&ClickableControl, &GlobalTransform)>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut hovered: Option<ResMut<HoveredCockpitControl>>,
    mut stick: ResMut<crate::Stick>,
    mut seat: Option<ResMut<CockpitSeat>>,
    mut hud: ResMut<crate::hud::HudState>,
    mut lx: Option<ResMut<crate::lx9000::Lx9000Screen>>,
    mut inst: Option<ResMut<crate::Instruments>>,
    pause: Option<Res<crate::pause::Pause>>,
) {
    let Some(hovered) = hovered.as_deref_mut() else {
        return;
    };
    // Sous le menu de pause, ni les commandes du poste ni la molette ne doivent réagir.
    let en_pause = pause.is_some_and(|p| p.ouverte());
    if en_pause || !matches!(*mode, CamMode::Cockpit | CamMode::Wool) {
        *hovered = HoveredCockpitControl::default();
        wheel.clear();
        return;
    }
    let Ok(win) = windows.single() else { return };
    let Ok((cam, cam_tf)) = cams.single() else {
        return;
    };
    let mut best: Option<(f32, &ClickableControl)> = None;
    // La caméra peut dessiner dans une image réduite (échelle de rendu) : la souris est ramenée à sa taille.
    if let Some(cursor) = win
        .cursor_position()
        .map(|c| c * cam.logical_target_size().unwrap_or(win.size()) / win.size())
        && let Ok(ray) = cam.viewport_to_world(cam_tf, cursor)
    {
        for (ctrl, tf) in &clickables {
            if let Some(d) = ray_sphere_hit(ray, tf.translation(), ctrl.radius_m)
                && best.is_none_or(|(bd, _)| d < bd)
            {
                best = Some((d, ctrl));
            }
        }
    }
    if let Some((_, ctrl)) = best {
        hovered.action = Some(ctrl.action);
        hovered.label = Some(ctrl.label_fr);
        if buttons.just_pressed(MouseButton::Left) {
            apply_cockpit_click(
                ctrl.action,
                &mut stick,
                seat.as_deref_mut(),
                &mut hud,
                lx.as_deref_mut(),
                inst.as_deref_mut(),
            );
        }
        let mut scroll_y = 0.0f32;
        for ev in wheel.read() {
            scroll_y += ev.y;
        }
        if scroll_y != 0.0 {
            if ctrl.action == CockpitClickAction::AirbrakeStep {
                let cur = stick.click_brake_target.unwrap_or(stick.brake);
                stick.click_brake_target = Some((cur + 0.15 * scroll_y as f64).clamp(0.0, 1.0));
            } else if ctrl.action == CockpitClickAction::QnhStep
                && let Some(i) = inst.as_deref_mut()
            {
                i.0.altimeter.adjust_qnh(scroll_y as f64);
            } else if ctrl.action == CockpitClickAction::McStep
                && let Some(i) = inst.as_deref_mut()
            {
                i.0.mc_ms = (i.0.mc_ms + 0.25 * scroll_y as f64).clamp(0.0, 5.0);
            }
        }
    } else {
        *hovered = HoveredCockpitControl::default();
        wheel.clear();
    }
}

pub fn apply_cockpit_click(
    action: CockpitClickAction,
    stick: &mut crate::Stick,
    seat: Option<&mut CockpitSeat>,
    hud: &mut crate::hud::HudState,
    lx: Option<&mut crate::lx9000::Lx9000Screen>,
    inst: Option<&mut crate::Instruments>,
) {
    match action {
        CockpitClickAction::ReleaseTow => {
            stick.click_release_timer = 0.75;
        }
        CockpitClickAction::AirbrakeStep => {
            let cur = stick.click_brake_target.unwrap_or(stick.brake);
            let next = if cur < 0.25 {
                0.5
            } else if cur < 0.85 {
                1.0
            } else {
                0.0
            };
            stick.click_brake_target = Some(next);
        }
        CockpitClickAction::ToggleGear => {
            stick.gear_up = 1.0 - stick.gear_up;
        }
        CockpitClickAction::FlapsStep => {
            stick.flap = if stick.flap >= 0.9 {
                -1.0
            } else {
                (stick.flap + 0.5).clamp(-1.0, 1.0)
            };
        }
        CockpitClickAction::TowReady => {
            stick.click_tow_ready_timer = 0.25;
        }
        CockpitClickAction::ToggleSeat => {
            if let Some(s) = seat {
                *s = s.toggle();
            }
        }
        CockpitClickAction::TogglePureHud => {
            hud.visible = !hud.visible;
        }
        CockpitClickAction::LxZoomNext => {
            if let Some(screen) = lx {
                screen.range_km = match screen.range_km as i32 {
                    0..=3 => 5.5,
                    4..=7 => 12.0,
                    8..=15 => 25.0,
                    _ => 2.5,
                };
            }
        }
        CockpitClickAction::QnhStep => {
            if let Some(i) = inst {
                i.0.altimeter.adjust_qnh(1.0);
            }
        }
        CockpitClickAction::McStep => {
            if let Some(i) = inst {
                i.0.step_mc();
            }
        }
        CockpitClickAction::ToggleMaster => {
            if let Some(i) = inst {
                i.0.bus.master_on = !i.0.bus.master_on;
            }
        }
        CockpitClickAction::SwapRadioFreq => {
            if let Some(i) = inst {
                i.0.radio.swap();
            }
        }
    }
}

/// Visibilité selon le mode de caméra : cockpit et pilote en vue cockpit seulement ; fil de laine en vue cockpit et en vue
/// « décor + fil de laine » ; fuselage extérieur masqué en vue cockpit ; tout le planeur masqué en vues « décor ».
pub fn update_visibility(
    mode: Res<CamMode>,
    fidele: Option<Res<CockpitFidele>>,
    a_pied: Option<Res<crate::a_pied::APied>>,
    mut root: Query<&mut Visibility, (With<GliderRoot>, Without<CockpitRoot>, Without<PilotRoot>)>,
    mut cockpit: Query<
        (&mut Visibility, Has<PilotRoot>),
        (
            Or<(With<CockpitRoot>, With<PilotRoot>)>,
            Without<GliderRoot>,
            Without<ExteriorBody>,
            Without<WoolSegment>,
        ),
    >,
    mut wool: Query<
        &mut Visibility,
        (
            With<WoolSegment>,
            Without<GliderRoot>,
            Without<ExteriorBody>,
            Without<CockpitRoot>,
            Without<PilotRoot>,
        ),
    >,
    mut exterior: Query<
        &mut Visibility,
        (
            With<ExteriorBody>,
            Without<GliderRoot>,
            Without<CockpitRoot>,
        ),
    >,
) {
    let (in_cockpit, scenery) = (
        *mode == CamMode::Cockpit,
        matches!(*mode, CamMode::Scenery | CamMode::Wool),
    );
    let wool_on = matches!(*mode, CamMode::Cockpit | CamMode::Wool);
    for mut v in &mut wool {
        // Le fil est un enfant du planeur : en vue « décor + fil », le planeur est masqué, donc le fil est forcé visible.
        *v = match *mode {
            CamMode::Wool => Visibility::Visible,
            _ if wool_on => Visibility::Inherited,
            _ => Visibility::Hidden,
        };
    }
    for mut v in &mut root {
        *v = if scenery {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    let fidele = fidele.is_some();
    let debout = a_pied.is_some_and(|a| a.au_sol());
    for (mut v, corps) in &mut cockpit {
        // Le pilote debout n'est plus assis à son poste.
        *v = if in_cockpit || (fidele && debout && !corps) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for mut v in &mut exterior {
        *v = if in_cockpit && !fidele {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

/// Regard à la souris : clic droit maintenu, le mouvement tourne la tête (0,12° par pixel) ; clic du milieu : regarder devant.
pub fn look_mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    mode: Res<CamMode>,
    mut look: ResMut<HeadLook>,
) {
    if !matches!(*mode, CamMode::Cockpit | CamMode::Wool | CamMode::Scenery) {
        return;
    }
    if buttons.just_pressed(MouseButton::Middle) {
        *look = HeadLook::default();
    }
    if buttons.pressed(MouseButton::Right) {
        look.yaw_deg = (look.yaw_deg + 0.12 * motion.delta.x).clamp(-170.0, 170.0);
        look.pitch_deg = (look.pitch_deg - 0.12 * motion.delta.y).clamp(-89.0, 89.0);
    }
}

/// Pavé numérique : 4/6 gauche-droite, 8/2 avant-arrière, 9/3 haut-bas, 5 remise à zéro, F8 siège avant/arrière.
pub fn head_keys(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut head: ResMut<Head>,
    mut seat: ResMut<CockpitSeat>,
    mode: Res<CamMode>,
) {
    if !matches!(*mode, CamMode::Cockpit | CamMode::Wool | CamMode::Scenery) {
        return;
    }
    if keys.just_pressed(KeyCode::F8) {
        *seat = seat.toggle();
    }
    let pressed = |k: KeyCode| f32::from(u8::from(keys.pressed(k)));
    let dt = time.delta_secs().min(0.1);
    let mut d = Vec3::new(
        pressed(KeyCode::Numpad6) - pressed(KeyCode::Numpad4),
        pressed(KeyCode::Numpad9) - pressed(KeyCode::Numpad3),
        // Avant = −Z : 8 avance la tête, 2 la recule.
        pressed(KeyCode::Numpad2) - pressed(KeyCode::Numpad8),
    );
    if d != Vec3::ZERO {
        d = d.normalize() * HEAD_SPEED * dt;
        head.0 = (head.0 + d).clamp(-HEAD_LIMIT, HEAD_LIMIT);
    }
    if keys.just_pressed(KeyCode::Numpad5) {
        head.0 = Vec3::ZERO;
    }
    let released = [
        KeyCode::Numpad4,
        KeyCode::Numpad6,
        KeyCode::Numpad8,
        KeyCode::Numpad2,
        KeyCode::Numpad9,
        KeyCode::Numpad3,
        KeyCode::Numpad5,
    ]
    .iter()
    .any(|k| keys.just_released(*k));
    if released {
        head.save();
    }
}

/// Retient chaque nœud nommé du cockpit dès qu'il apparaît (une seule fois par nœud).
pub fn link_parts(new: Query<(Entity, &Name, &Transform), Added<Name>>, mut parts: ResMut<Parts>) {
    for (e, name, t) in &new {
        parts
            .0
            .insert(name.as_str().to_string(), (e, t.rotation, t.translation));
    }
}

/// Verre de la verrière : l'export glTF utilise la transmission (`KHR_materials_transmission`), qui rend ici un verre opaque et
/// noir. On la remplace, une fois le cockpit chargé, par une transparence simple (alpha 0,14) qui garde les micro-rayures
/// (textures de normale et de rugosité) et la teinte. Seul le verre a une transmission : c'est ce qui l'identifie.
pub fn fix_glass(
    parts: Res<Parts>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut done: Local<bool>,
) {
    if *done || !parts.0.contains_key("canopy_glass") {
        return;
    }
    let carbon = crate::toits_tuiles::load_tiling_image(
        "assets/textures/gen/cockpit_carbone_tableau.jpg",
        true,
    )
    .map(|img| images.add(img));
    let ids: Vec<_> = materials.ids().collect();
    let mut fixed = 0;
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            if m.specular_transmission > 0.0 {
                m.specular_transmission = 0.0;
                m.diffuse_transmission = 0.0;
                m.alpha_mode = AlphaMode::Blend;
                m.perceptual_roughness = 0.06;
                m.reflectance = 0.92;
                let c = m.base_color.to_srgba();
                m.base_color = Color::srgba(c.red, c.green, c.blue, 0.13);
                fixed += 1;
            } else if let Some(ref c_tex) = carbon
                && m.alpha_mode == AlphaMode::Opaque
                && m.base_color_texture.is_none()
            {
                let c = m.base_color.to_srgba();
                let luma = 0.299 * c.red + 0.587 * c.green + 0.114 * c.blue;
                if luma < 0.24 {
                    m.base_color_texture = Some(c_tex.clone());
                    m.base_color = Color::srgb(0.85, 0.87, 0.90);
                    m.perceptual_roughness = 0.42;
                }
            }
        }
    }
    if fixed > 0 {
        *done = true;
        eprintln!("cockpit : verre de verrière + tableau carbone ({fixed} verre)");
    }
}

pub fn release_tug_curve(timer: f32) -> f32 {
    if timer <= 0.0 {
        return 0.0;
    }
    if timer > 0.85 {
        ((1.15 - timer) / 0.30).clamp(0.0, 1.0)
    } else if timer > 0.65 {
        1.0 - 0.72 * ((0.85 - timer) / 0.20).clamp(0.0, 1.0)
    } else if timer > 0.35 {
        0.28 + 0.72 * ((0.65 - timer) / 0.30).clamp(0.0, 1.0)
    } else {
        (timer / 0.35).clamp(0.0, 1.0)
    }
}

/// Anime le manche, le palonnier, le pilote et les leviers d'après les commandes appliquées, et le fil de laine d'après le dérapage.
#[allow(clippy::too_many_arguments)]
pub fn animate(
    clock: Res<Clock>,
    time: Res<Time>,
    parts: Res<Parts>,
    mode: Res<CamMode>,
    inst: Option<Res<crate::Instruments>>,
    mut transforms: Query<&mut Transform, (Without<WoolSegment>, Without<PilotArm>)>,
    anchors: Query<&GlobalTransform>,
    fil: Option<Res<AncrageFil>>,
    root: Query<&GlobalTransform, With<GliderRoot>>,
    mut wool: Query<(&WoolSegment, &mut Transform), Without<PilotArm>>,
    mut arms: Query<(&PilotArm, &mut Transform), Without<WoolSegment>>,
    mut wool_filter: Local<YawStringFilter>,
    mut release_timer: Local<f32>,
) {
    if !matches!(*mode, CamMode::Cockpit | CamMode::Wool) {
        return;
    }
    let _prof = crate::prof::scope("cockpit_view::animate");
    let s = &clock.cur;
    let c = s.controls;
    let rot = |name: &str,
               f: &dyn Fn(Quat) -> Quat,
               transforms: &mut Query<
        &mut Transform,
        (Without<WoolSegment>, Without<PilotArm>),
    >| {
        if let Some((e, rest, _)) = parts.0.get(name)
            && let Ok(mut t) = transforms.get_mut(*e)
        {
            t.rotation = f(*rest);
        }
    };
    let (pitch, roll) = (c.pitch as f32, c.roll as f32);
    // Tirer le manche (pitch > 0) : le haut va vers l'arrière (+Z) ; roulis à droite : le haut va vers la droite (+X).
    rot(
        "stick",
        &|r| r * Quat::from_rotation_x(0.30 * pitch) * Quat::from_rotation_z(-0.35 * roll),
        &mut transforms,
    );
    rot(
        "airbrake_handle",
        &|r| r * Quat::from_rotation_x(-0.8 * (c.airbrake as f32).clamp(0.0, 1.0)),
        &mut transforms,
    );
    rot(
        "flap_lever",
        &|r| r * Quat::from_rotation_x(0.35 * (s.flap as f32).clamp(-1.0, 1.0)),
        &mut transforms,
    );
    rot(
        "gear_lever",
        &|r| r * Quat::from_rotation_x(if s.gear > 0.5 { 0.0 } else { 0.9 }),
        &mut transforms,
    );
    // Palonnier : un pied avance, l'autre recule (rudder > 0 : pied droit en avant, donc −Z).
    let rud = c.rudder as f32;
    for (name, sign) in [("pedal_right", -1.0), ("pedal_left", 1.0)] {
        if let Some((e, _, rest)) = parts.0.get(name)
            && let Ok(mut t) = transforms.get_mut(*e)
        {
            t.translation = *rest + Vec3::new(0.0, 0.0, 0.05 * sign * rud);
        }
    }
    if c.release > 0.5 && *release_timer <= 0.15 {
        *release_timer = 1.15;
    } else if *release_timer > 0.0 {
        *release_timer = (*release_timer - time.delta_secs()).max(0.0);
    }
    let tug = release_tug_curve(*release_timer).max(c.release as f32);
    if let Some((e, _, rest)) = parts.0.get("release_handle")
        && let Ok(mut t) = transforms.get_mut(*e)
    {
        t.translation = *rest + Vec3::new(0.0, 0.0, 0.075 * tug);
    }

    // Bras & mains du pilote : main droite sur le manche, main gauche sur les aérofreins ou tirant la poignée de largage.
    for (arm, mut tr) in &mut arms {
        if arm.is_left {
            let reach = if *release_timer > 0.0 { 1.0 } else { 0.0 };
            let ab = c.airbrake as f32;
            tr.translation = EYE
                + Vec3::new(
                    -0.17 + 0.08 * reach,
                    -0.25 + 0.04 * reach,
                    -0.24 - 0.12 * reach + 0.08 * tug + 0.10 * ab,
                );
            tr.rotation = Quat::from_euler(EulerRot::YXZ, -0.22 * reach, 1.15 - 0.25 * reach, 0.0);
        } else {
            tr.translation = EYE + Vec3::new(0.06 + 0.06 * roll, -0.27, -0.24 + 0.06 * pitch);
            tr.rotation = Quat::from_euler(
                EulerRot::YXZ,
                -0.15 * roll,
                1.15 + 0.20 * pitch,
                -0.25 * roll,
            );
        }
    }

    // Aiguilles des instruments (échelles de `tools/blender/README.md`, NON VÉRIFIÉES, d'un planeur générique) : chaque
    // aiguille tourne autour de son axe local +Z (normale du cadran vers le pilote) ; sens horaire vu du pilote = angle négatif.
    let needle = |name: &str,
                  deg: f32,
                  transforms: &mut Query<
        &mut Transform,
        (Without<WoolSegment>, Without<PilotArm>),
    >| {
        if let Some((e, rest, _)) = parts.0.get(name)
            && let Ok(mut t) = transforms.get_mut(*e)
        {
            t.rotation = *rest * Quat::from_rotation_z(-deg.to_radians());
        }
    };
    let ias_kmh = inst
        .as_ref()
        .map_or((s.airspeed * 3.6) as f32, |i| i.0.ias_kmh as f32);
    let te_vario = inst
        .as_ref()
        .map_or(s.te_vario as f32, |i| i.0.te_vario_ms as f32);
    let alt = inst
        .as_ref()
        .map_or(s.pos.z as f32, |i| i.0.indicated_alt_m as f32);
    let cap = inst.as_ref().map_or(
        (90.0 - s.heading.to_degrees()).rem_euclid(360.0) as f32,
        |i| i.0.compass_deg as f32,
    );
    needle("needle_asi", needle_asi_deg(ias_kmh), &mut transforms);
    needle("needle_vario", needle_vario_deg(te_vario), &mut transforms);
    needle("needle_alt_long", alt * 0.36, &mut transforms);
    needle("needle_alt_short", alt * 0.036, &mut transforms);
    // Compas : la rose tourne de +cap (cap boussole, 0 = nord, sens horaire).
    if let Some((e, rest, _)) = parts.0.get("needle_compass")
        && let Ok(mut t) = transforms.get_mut(*e)
    {
        t.rotation = *rest * Quat::from_rotation_z(cap.to_radians());
    }

    // Fil de laine (NG-07) : vitesse air relative à la verrière `v_rel = (vel - wind)_corps + ω × r_verrière`,
    // filtrage du premier ordre, flottement aérodynamique et butée de contact verrière.
    let a = wool_filter.step(
        s.vel,
        s.wind,
        s.quat,
        s.omega,
        s.alpha,
        time.elapsed_secs_f64(),
        time.delta_secs_f64(),
    ) as f32;
    // Point d'attache : la verrière du type, sinon le nœud `yaw_string_anchor` (converti dans le repère du planeur),
    // sinon un point par défaut au-dessus de la planche.
    let anchor = fil.map(|f| f.0).unwrap_or_else(|| {
        parts
            .0
            .get("yaw_string_anchor")
            .and_then(|(e, _, _)| anchors.get(*e).ok())
            .zip(root.single().ok())
            .map(|(g, r)| r.affine().inverse().transform_point3(g.translation()))
            .unwrap_or(EYE + Vec3::new(0.0, 0.2, -0.55))
    });
    // Le fil part vers l'arrière (+Z) et s'incline de `a` autour de la verticale ; chaque segment s'incline un peu plus.
    let mut p = anchor;
    for (seg, mut tr) in &mut wool {
        let ang = a * (0.55 + 0.45 * seg.0 as f32 / WOOL_SEGMENTS as f32);
        let dir = Vec3::new(
            ang.sin(),
            -0.04 * seg.0 as f32 / WOOL_SEGMENTS as f32,
            ang.cos(),
        )
        .normalize();
        let mid = p + dir * (0.5 * WOOL_SEGMENT_LEN);
        tr.translation = mid;
        tr.rotation = Quat::from_rotation_arc(Vec3::Z, dir);
        p += dir * WOOL_SEGMENT_LEN;
    }
}

/// Angle (degrés, sens horaire depuis le repos) de l'aiguille du badin : 0 à 300 km/h sur 330°.
pub fn needle_asi_deg(kmh: f32) -> f32 {
    1.1 * kmh.clamp(0.0, 300.0)
}

/// Angle de l'aiguille du variomètre : −5 à +5 m/s sur 270°, repos en butée basse (−5 m/s).
pub fn needle_vario_deg(ms: f32) -> f32 {
    27.0 * (ms.clamp(-5.0, 5.0) + 5.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_bras_amene_le_poignet_sur_la_cible_ou_se_tend_vers_elle() {
        let epaule = Vec3::new(-0.18, 0.23, -0.81);
        let (haut, bas) = (Vec3::new(-0.11, -0.24, -0.14), Vec3::new(0.03, 0.19, -0.19));
        let poignet = |c: Vec3| {
            let (h, b) = plier(epaule, haut, bas, c, Vec3::new(-0.45, -1.0, 0.1));
            epaule + h * (haut + b * bas)
        };
        let proche = Vec3::new(-0.14, -0.03, -1.21);
        assert!(
            poignet(proche).distance(proche) < 0.005,
            "{}",
            poignet(proche)
        );
        let loin = Vec3::new(-0.2, 0.0, -2.5);
        let p = poignet(loin);
        let tendu = haut.length() + bas.length();
        assert!((p.distance(epaule) - tendu).abs() < 0.01);
        assert!((p - epaule).normalize().dot((loin - epaule).normalize()) > 0.999);
    }

    #[test]
    fn le_fil_de_laine_se_colle_devant_le_pilote_sous_ses_yeux() {
        let mut images = Assets::<Image>::default();
        let kind = crate::menu_data::GliderKind::Ask21;
        let ac = crate::ac3d::load_glider_ac(kind).expect("ASK 21");
        let octets =
            crate::glb_aircraft::read_asset_bytes("assets/models/planeurs/ask21_cockpit.glb")
                .expect("cockpit ASK 21");
        let modele = crate::glb_scene::lire(&octets, &mut images).expect("modèle");
        let oeil = modele.position("eye_front").expect("œil") * ac.echelle;
        let fil = dessus_verriere(&ac, oeil.z - 0.85).expect("verrière devant le pilote");
        assert!(
            fil.y < oeil.y && fil.y > oeil.y - 0.45,
            "fil {fil:?}, œil {oeil:?}"
        );
    }

    #[test]
    fn la_tete_se_relit_et_reste_dans_ses_limites() {
        let h = Head(Vec3::new(0.1, -0.05, 0.2));
        assert_eq!(Head::from_text(&h.to_text()), h);
        // Valeurs hors limites bornées, valeurs illisibles ou non finies ignorées.
        let r = Head::from_text("x=9\ny=-9\nz=nan\nx2=1\nn'importe quoi");
        assert_eq!(r.0.x, HEAD_LIMIT.x);
        assert_eq!(r.0.y, -HEAD_LIMIT.y);
        assert_eq!(r.0.z, 0.0);
        assert_eq!(Head::from_text(""), Head(Vec3::ZERO));
    }

    #[test]
    fn les_echelles_des_aiguilles_suivent_le_tableau_du_cockpit() {
        // Badin : 0 → 0°, 100 km/h → 110°, 190 → 209°, 280 → 308°, 300 → 330° ; borné.
        assert_eq!(needle_asi_deg(0.0), 0.0);
        assert!((needle_asi_deg(100.0) - 110.0).abs() < 1e-3);
        assert!((needle_asi_deg(190.0) - 209.0).abs() < 1e-3);
        assert!((needle_asi_deg(300.0) - 330.0).abs() < 1e-3);
        assert_eq!(needle_asi_deg(999.0), 330.0);
        assert_eq!(needle_asi_deg(-5.0), 0.0);
        // Variomètre : −5 → 0°, 0 → 135°, +2,5 → 202,5°, +5 → 270° ; borné.
        assert_eq!(needle_vario_deg(-5.0), 0.0);
        assert!((needle_vario_deg(0.0) - 135.0).abs() < 1e-3);
        assert!((needle_vario_deg(2.5) - 202.5).abs() < 1e-3);
        assert_eq!(needle_vario_deg(50.0), 270.0);
    }

    #[test]
    fn le_regard_par_defaut_est_vers_l_avant_et_tourne_du_bon_cote() {
        // Au repos : devant, un peu baissé (tableau de bord et rebords du poste dans le champ).
        let repos = HeadLook::default().rotation() * Vec3::NEG_Z;
        assert!(repos.x.abs() < 1e-5 && repos.z < -0.9);
        assert!((repos.y - REGARD_REPOS_DEG.to_radians().sin()).abs() < 1e-5);
        let avant = HeadLook {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
        }
        .rotation()
            * Vec3::NEG_Z;
        assert!((avant - Vec3::NEG_Z).length() < 1e-5);
        // 90° à droite : le regard va vers +X ; 90° vers le haut : vers +Y.
        let droite = HeadLook {
            yaw_deg: 90.0,
            pitch_deg: 0.0,
        }
        .rotation()
            * Vec3::NEG_Z;
        assert!((droite - Vec3::X).length() < 1e-4, "{droite:?}");
        let haut = HeadLook {
            yaw_deg: 0.0,
            pitch_deg: 90.0,
        }
        .rotation()
            * Vec3::NEG_Z;
        assert!((haut - Vec3::Y).length() < 1e-4, "{haut:?}");
    }

    #[test]
    fn l_oeil_suit_le_decalage_de_la_tete() {
        assert_eq!(Head::default().eye(), EYE);
        assert_eq!(
            Head(Vec3::new(0.0, 0.1, 0.0)).eye(),
            EYE + Vec3::new(0.0, 0.1, 0.0)
        );
    }

    #[test]
    fn largage_cable_fait_deux_a_coups_de_confirmation() {
        let p1 = release_tug_curve(0.86);
        let mid = release_tug_curve(0.65);
        let p2 = release_tug_curve(0.35);
        assert!(p1 > 0.90 && mid < 0.35 && p2 > 0.95);
        assert_eq!(release_tug_curve(0.0), 0.0);
    }

    #[test]
    fn bascule_siege_avant_arriere_ask21() {
        assert_eq!(CockpitSeat::default(), CockpitSeat::Front);
        assert_eq!(CockpitSeat::Front.offset(), Vec3::ZERO);
        let rear = CockpitSeat::Front.toggle();
        assert_eq!(rear, CockpitSeat::Rear);
        assert!(rear.offset().z > 0.9 && rear.offset().y > 0.05);
        assert_eq!(rear.toggle(), CockpitSeat::Front);
    }

    #[test]
    fn ng12_raycast_et_actions_cockpit_unifiees() {
        let ray = Ray3d::new(Vec3::ZERO, Dir3::NEG_Z);
        let hit = ray_sphere_hit(ray, Vec3::new(0.0, 0.0, -2.0), 0.1);
        assert!(hit.is_some_and(|d| (d - 1.9).abs() < 1e-4));
        assert!(ray_sphere_hit(ray, Vec3::new(0.5, 0.0, -2.0), 0.1).is_none());

        let mut stick = crate::Stick::default();
        let mut seat = CockpitSeat::Front;
        let mut hud = crate::hud::HudState::default();

        apply_cockpit_click(
            CockpitClickAction::ReleaseTow,
            &mut stick,
            Some(&mut seat),
            &mut hud,
            None,
            None,
        );
        assert!(stick.click_release_timer > 0.5);

        apply_cockpit_click(
            CockpitClickAction::AirbrakeStep,
            &mut stick,
            Some(&mut seat),
            &mut hud,
            None,
            None,
        );
        assert_eq!(stick.click_brake_target, Some(0.5));
        apply_cockpit_click(
            CockpitClickAction::AirbrakeStep,
            &mut stick,
            Some(&mut seat),
            &mut hud,
            None,
            None,
        );
        assert_eq!(stick.click_brake_target, Some(1.0));
        apply_cockpit_click(
            CockpitClickAction::AirbrakeStep,
            &mut stick,
            Some(&mut seat),
            &mut hud,
            None,
            None,
        );
        assert_eq!(stick.click_brake_target, Some(0.0));

        apply_cockpit_click(
            CockpitClickAction::TogglePureHud,
            &mut stick,
            Some(&mut seat),
            &mut hud,
            None,
            None,
        );
        assert!(!hud.visible, "le bouton vue pure bascule le HUD");

        apply_cockpit_click(
            CockpitClickAction::ToggleSeat,
            &mut stick,
            Some(&mut seat),
            &mut hud,
            None,
            None,
        );
        assert_eq!(seat, CockpitSeat::Rear);

        let mut inst = crate::Instruments::default();
        let qnh0 = inst.0.altimeter.qnh_hpa;
        apply_cockpit_click(
            CockpitClickAction::QnhStep,
            &mut stick,
            None,
            &mut hud,
            None,
            Some(&mut inst),
        );
        assert!((inst.0.altimeter.qnh_hpa - (qnh0 + 1.0)).abs() < 1e-6);
        apply_cockpit_click(
            CockpitClickAction::ToggleMaster,
            &mut stick,
            None,
            &mut hud,
            None,
            Some(&mut inst),
        );
        assert!(!inst.0.bus.master_on);
    }
}
