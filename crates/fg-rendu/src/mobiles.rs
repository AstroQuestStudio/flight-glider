//! Pièces mobiles des appareils `.glb` : tout nœud portant `extras.commande` devient une entité à part, imbriquée comme
//! dans le fichier, que l'état du vol fait tourner ou coulisser autour de son origine (la charnière).
//!
//! Propriétés d'un nœud : `commande` (voir [`Canal`]), `axe` (repère du nœud), `course` (degrés, sens de la main droite,
//! ou mètres si `mouvement` vaut `translation`), `courbe` facultative `[[valeur, fraction], …]`, `rayon` (roues, m).
//! Au repos (valeur 0) la pièce est à sa place dans le fichier.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::ac3d::{AcMaterialKind, GeoAccum, Zone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canal {
    /// Ailerons : +1 = incliner à droite (le sens de chaque côté est dans la course du fichier).
    Aileron,
    /// +1 = tirer.
    Profondeur,
    /// +1 = palonnier droit.
    Direction,
    /// −1 (négatif) … +1 (atterrissage).
    Volets,
    Aerofreins,
    /// 0 = sorti, 1 = rentré.
    RentreeTrain,
    Roue,
    Verriere,
    VerriereArriere,
    Verrou,
    VerrouArriere,
    Largage,
    Compensateur,
    SortieMoteur,
    Helice,
}

impl Canal {
    pub fn lire(nom: &str) -> Option<Self> {
        Some(match nom {
            "aileron_g" | "aileron_d" | "aileron" => Self::Aileron,
            "profondeur" => Self::Profondeur,
            "direction" => Self::Direction,
            "volets" => Self::Volets,
            "aerofreins" => Self::Aerofreins,
            "rentree_train" => Self::RentreeTrain,
            "roue" => Self::Roue,
            "verriere" => Self::Verriere,
            "verriere_arriere" => Self::VerriereArriere,
            "verrou" => Self::Verrou,
            "verrou_arriere" => Self::VerrouArriere,
            "largage" => Self::Largage,
            "compensateur" => Self::Compensateur,
            "sortie_moteur" => Self::SortieMoteur,
            "helice" => Self::Helice,
            _ => return None,
        })
    }

    /// La pièce suit la flexion de l'aile.
    fn sur_l_aile(self) -> bool {
        // Les roulettes de saumon suivent aussi ; près du fuselage la flexion est nulle, les roues du train ne bougent pas.
        matches!(
            self,
            Self::Aileron | Self::Volets | Self::Aerofreins | Self::Roue
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Commande {
    pub canal: Canal,
    pub axe: Vec3,
    /// Radians, ou mètres en translation.
    pub course: f32,
    pub translation: bool,
    pub courbe: Vec<[f32; 2]>,
    /// Rayon d'une roue (m).
    pub rayon: f32,
}

impl Commande {
    /// Lit les propriétés d'un nœud ; `None` si ce n'est pas une pièce mobile connue.
    pub fn du_json(extras: &serde_json::Value) -> Option<Self> {
        let canal = Canal::lire(extras.get("commande")?.as_str()?)?;
        let nombre = |v: &serde_json::Value| v.as_f64().map(|x| x as f32).filter(|x| x.is_finite());
        let axe = extras.get("axe").and_then(|a| {
            let a = a.as_array()?;
            Some(Vec3::new(
                nombre(a.first()?)?,
                nombre(a.get(1)?)?,
                nombre(a.get(2)?)?,
            ))
        });
        let axe = axe.and_then(Vec3::try_normalize).unwrap_or(Vec3::X);
        let translation = extras.get("mouvement").and_then(|m| m.as_str()) == Some("translation");
        let course = extras.get("course").and_then(nombre).unwrap_or(0.0);
        let courbe = extras
            .get("courbe")
            .and_then(|c| c.as_array())
            .map(|points| {
                points
                    .iter()
                    .filter_map(|p| Some([nombre(p.get(0)?)?, nombre(p.get(1)?)?]))
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            canal,
            axe,
            course: if translation {
                course
            } else {
                course.to_radians()
            },
            translation,
            courbe,
            rayon: extras.get("rayon").and_then(nombre).unwrap_or(0.2),
        })
    }

    /// Fraction de la course pour une valeur de commande (courbe affine par morceaux, bornée à ses extrémités).
    pub fn fraction(&self, v: f32) -> f32 {
        let c = &self.courbe;
        let (Some(premier), Some(dernier)) = (c.first(), c.last()) else {
            return v;
        };
        if v <= premier[0] {
            return premier[1];
        }
        for w in c.windows(2) {
            let ([a, x], [b, y]) = (w[0], w[1]);
            if v <= b {
                return if b > a {
                    x + (y - x) * (v - a) / (b - a)
                } else {
                    y
                };
            }
        }
        dernier[1]
    }

    /// Place de la pièce pour l'état donné, à partir de sa place au repos.
    pub fn placer(&self, repos: &Transform, etat: &Etat) -> Transform {
        let mut t = *repos;
        let angle_libre = match self.canal {
            Canal::Roue => Some((etat.roulage_m / self.rayon.max(0.02)) % std::f32::consts::TAU),
            Canal::Helice => Some(etat.helice_rad),
            _ => None,
        };
        if let Some(a) = angle_libre {
            t.rotation = repos.rotation * Quat::from_axis_angle(self.axe, a);
            return t;
        }
        let f = self.fraction(etat.valeur(self.canal)) * self.course;
        if self.translation {
            t.translation += repos.rotation * self.axe * f;
        } else {
            t.rotation = repos.rotation * Quat::from_axis_angle(self.axe, f);
        }
        t
    }
}

/// Valeurs des commandes à un instant.
#[derive(Clone, Copy, Debug, Default)]
pub struct Etat {
    pub aileron: f32,
    pub profondeur: f32,
    pub direction: f32,
    pub volets: f32,
    pub aerofreins: f32,
    pub rentree_train: f32,
    /// Ouverture de la verrière, 0..1 : les verrous bougent d'abord, la verrière ensuite.
    pub ouverture: f32,
    pub largage: f32,
    pub sortie_moteur: f32,
    pub roulage_m: f32,
    pub helice_rad: f32,
}

impl Etat {
    fn valeur(&self, canal: Canal) -> f32 {
        const PART_VERROU: f32 = 0.15;
        match canal {
            Canal::Aileron => self.aileron,
            Canal::Profondeur => self.profondeur,
            Canal::Direction => self.direction,
            Canal::Volets => self.volets,
            Canal::Aerofreins => self.aerofreins,
            Canal::RentreeTrain => self.rentree_train,
            Canal::Verriere | Canal::VerriereArriere => {
                ((self.ouverture - PART_VERROU) / (1.0 - PART_VERROU)).clamp(0.0, 1.0)
            }
            Canal::Verrou | Canal::VerrouArriere => (self.ouverture / PART_VERROU).clamp(0.0, 1.0),
            Canal::Largage => self.largage,
            Canal::SortieMoteur => self.sortie_moteur,
            Canal::Compensateur | Canal::Roue | Canal::Helice => 0.0,
        }
    }
}

/// Une pièce mobile en cours de lecture : géométrie dans son propre repère.
pub struct PieceBrute {
    pub commande: Commande,
    /// Place au repos par rapport au parent.
    pub repos: Transform,
    pub parent: Option<usize>,
    pub geos: HashMap<(AcMaterialKind, Zone), GeoAccum>,
}

/// Une pièce mobile prête à afficher. Les parents précèdent toujours leurs enfants.
pub struct Piece {
    pub commande: Commande,
    pub repos: Transform,
    pub parent: Option<usize>,
    pub maillages: Vec<(AcMaterialKind, Zone, Mesh)>,
    /// Demi-envergure si la pièce suit la flexion de l'aile.
    pub aile: Option<f32>,
}

/// Composant porté par l'entité d'une pièce.
#[derive(Component, Clone)]
pub struct PieceMobile {
    pub commande: Commande,
    pub repos: Transform,
    /// Demi-envergure si la pièce suit la flexion de l'aile.
    pub aile: Option<f32>,
}

impl PieceMobile {
    /// Place de la pièce, flexion de l'aile comprise (`flex_m` = déplacement du bout d'aile).
    pub fn placer(&self, etat: &Etat, flex_m: f32) -> Transform {
        let mut t = self.commande.placer(&self.repos, etat);
        if let Some(demi) = self.aile {
            let u = ((self.repos.translation.x.abs() - 0.45) / demi.max(1.0)).clamp(0.0, 1.0);
            t.translation.y += flex_m * u * u;
        }
        t
    }
}

/// Met les pièces lues à l'échelle et construit leurs maillages.
pub fn finir(
    brutes: Vec<PieceBrute>,
    echelle: f32,
    decalage: Vec3,
    demi_envergure: f32,
) -> Vec<Piece> {
    brutes
        .into_iter()
        .map(|b| {
            let mut repos = b.repos;
            if b.parent.is_none() {
                repos.translation -= decalage;
            }
            repos.translation *= echelle;
            let mut commande = b.commande;
            if commande.translation {
                commande.course *= echelle;
            }
            commande.rayon *= echelle;
            let mut maillages = Vec::new();
            let mut geos: Vec<_> = b.geos.into_iter().collect();
            geos.sort_by_key(|((m, z), _)| (*m as u8, *z as u8));
            for ((matiere, zone), mut geo) in geos {
                for p in &mut geo.positions {
                    *p = (Vec3::from(*p) * echelle).to_array();
                }
                if let Some(mesh) = geo.into_mesh() {
                    maillages.push((matiere, zone, mesh));
                }
            }
            let aile =
                (b.parent.is_none() && commande.canal.sur_l_aile()).then_some(demi_envergure);
            Piece {
                commande,
                repos,
                parent: b.parent,
                maillages,
                aile,
            }
        })
        .collect()
}

/// Crée les entités des pièces sous `racine`. `matieres` : coque, liseré, sombre, verrière. `anime` : la pièce suivra le
/// vol ([`animer`]) ; sinon elle reste au repos. `marque` complète chaque maillage (marqueurs de scène, couches…).
pub fn garnir(
    commands: &mut Commands,
    racine: Entity,
    pieces: Vec<Piece>,
    meshes: &mut Assets<Mesh>,
    matieres: [&Handle<StandardMaterial>; 4],
    anime: bool,
    mut marque: impl FnMut(&mut EntityCommands),
) {
    let mut entites: Vec<Entity> = Vec::with_capacity(pieces.len());
    for p in pieces {
        let parent = p
            .parent
            .and_then(|i| entites.get(i).copied())
            .unwrap_or(racine);
        let mut piece = commands.spawn((p.repos, Visibility::default(), ChildOf(parent)));
        if anime {
            piece.insert(PieceMobile {
                commande: p.commande,
                repos: p.repos,
                aile: p.aile,
            });
        }
        let entite = piece.id();
        entites.push(entite);
        for (matiere, zone, mesh) in p.maillages {
            let mat = match matiere {
                AcMaterialKind::Body => matieres[0],
                AcMaterialKind::Trim => matieres[1],
                AcMaterialKind::Dark => matieres[2],
                AcMaterialKind::Canopy => matieres[3],
            };
            let mut e = commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat.clone()),
                Transform::default(),
                zone,
                ChildOf(entite),
            ));
            marque(&mut e);
        }
    }
}

/// Maillages de verrière des pièces mobiles, avec leur place au repos (les charnières n'ont pas de rotation au repos).
pub fn verrieres(pieces: &[Piece]) -> impl Iterator<Item = (&Mesh, Vec3)> {
    pieces.iter().enumerate().flat_map(move |(i, p)| {
        let mut place = p.repos.translation;
        let mut parent = p.parent;
        while let Some(j) = parent.filter(|&j| j < i) {
            place += pieces[j].repos.translation;
            parent = pieces[j].parent;
        }
        p.maillages
            .iter()
            .filter(|m| m.0 == AcMaterialKind::Canopy)
            .map(move |m| (&m.2, place))
    })
}

/// Distance roulée et angle de l'hélice, qui s'accumulent d'une image à l'autre.
#[derive(Default)]
pub struct Cumul {
    roulage_m: f32,
    helice_rad: f32,
}

/// Fait bouger les pièces du planeur du joueur d'après l'état du vol.
pub fn animer(
    clock: Res<crate::Clock>,
    time: Res<Time>,
    verriere: Option<Res<crate::a_pied::Verriere>>,
    mut cumul: Local<Cumul>,
    mut pieces: Query<(&PieceMobile, &mut Transform)>,
) {
    let s = &clock.cur;
    let dt = time.delta_secs();
    if s.agl < 1.5 {
        cumul.roulage_m = (cumul.roulage_m + s.vel.truncate().length() as f32 * dt) % 1000.0;
    }
    let tours = s.power.map_or(0.0, |p| p.rpm as f32 / 60.0);
    cumul.helice_rad =
        (cumul.helice_rad + tours * std::f32::consts::TAU * dt) % std::f32::consts::TAU;
    // L'hélice ne rentre que calée à l'horizontale ou au demi-tour : arrêtée, elle y revient doucement ; mât en
    // mouvement, elle y est.
    if s.power.is_some_and(|p| p.mast < 0.999) {
        cumul.helice_rad = 0.0;
    } else if tours < 1.0 {
        let cale = (cumul.helice_rad / std::f32::consts::PI).round() * std::f32::consts::PI;
        cumul.helice_rad += (cale - cumul.helice_rad).clamp(-dt, dt);
    }
    let c = s.controls;
    let etat = Etat {
        aileron: c.roll as f32,
        profondeur: c.pitch as f32,
        direction: c.rudder as f32,
        volets: s.flap as f32,
        aerofreins: c.airbrake as f32,
        rentree_train: 1.0 - s.gear as f32,
        ouverture: verriere.map_or(0.0, |v| v.0),
        largage: c.release as f32,
        sortie_moteur: s.power.map_or(0.0, |p| p.mast as f32),
        roulage_m: cumul.roulage_m,
        helice_rad: cumul.helice_rad,
    };
    let flex_m = ((s.load_factor as f32 - 1.0) * 0.24).clamp(-0.35, 0.85);
    for (piece, mut t) in &mut pieces {
        let voulu = piece.placer(&etat, flex_m);
        if *t != voulu {
            *t = voulu;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn essai(extras: serde_json::Value) -> Commande {
        Commande::du_json(&extras).expect("pièce mobile")
    }

    #[test]
    fn la_courbe_est_bornee_et_interpolee() {
        let c = essai(serde_json::json!({"commande": "verrou", "course": 40.0,
            "courbe": [[0.0, 0.0], [0.2, 1.0], [0.9, 1.0], [1.0, 0.0]]}));
        assert_eq!(c.fraction(-1.0), 0.0);
        assert!((c.fraction(0.1) - 0.5).abs() < 1e-6);
        assert_eq!(c.fraction(0.5), 1.0);
        assert!((c.fraction(0.95) - 0.5).abs() < 1e-6);
        assert_eq!(c.fraction(2.0), 0.0);
    }

    #[test]
    fn repos_a_zero_puis_rotation_ou_translation() {
        let repos = Transform::from_xyz(1.0, 2.0, 3.0);
        let r = essai(
            serde_json::json!({"commande": "aileron_d", "axe": [1.0, 0.0, 0.0], "course": 30.0}),
        );
        assert_eq!(r.placer(&repos, &Etat::default()), repos);
        let t = r.placer(
            &repos,
            &Etat {
                aileron: 1.0,
                ..default()
            },
        );
        assert!(
            t.rotation
                .abs_diff_eq(Quat::from_rotation_x(30f32.to_radians()), 1e-6)
        );
        let g = essai(
            serde_json::json!({"commande": "largage", "axe": [0.0, 0.0, 1.0],
            "course": 0.08, "mouvement": "translation"}),
        );
        let t = g.placer(
            &repos,
            &Etat {
                largage: 1.0,
                ..default()
            },
        );
        assert!(t.translation.abs_diff_eq(Vec3::new(1.0, 2.0, 3.08), 1e-6));
    }

    #[test]
    fn les_verrous_s_ouvrent_avant_la_verriere() {
        let e = Etat {
            ouverture: 0.1,
            ..default()
        };
        assert!(e.valeur(Canal::Verrou) > 0.5 && e.valeur(Canal::Verriere) == 0.0);
        let e = Etat {
            ouverture: 1.0,
            ..default()
        };
        assert!((e.valeur(Canal::Verriere) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn un_noeud_sans_commande_connue_n_est_pas_mobile() {
        for j in [
            serde_json::json!({"axe": [0.0, 0.0, 1.0], "course": 90.0}),
            serde_json::json!({"commande": "inconnue"}),
        ] {
            assert!(Commande::du_json(&j).is_none());
        }
    }
}
