//! Champs réels : le Registre parcellaire graphique (RPG, IGN et ASP, Licence Ouverte Etalab 2.0) donne le contour de
//! chaque parcelle agricole et sa culture. On en tire une carte vue de dessus (culture, sens du travail, distance à la
//! bordure) que le sol lit pour dessiner chaque champ, et l'apparence de chaque culture selon le mois.
//!
//! Le calendrier et les teintes sont ceux d'une année type dans le nord de la France, écrits de mémoire : NON VÉRIFIÉS.

use std::path::Path;

use crate::vegetation::{load_layer, read_polygons};

/// Famille de culture, au sens de ce qu'on voit du ciel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Culture {
    #[default]
    Aucune = 0,
    Cereale = 1,
    Mais = 2,
    Colza = 3,
    Tournesol = 4,
    Lin = 5,
    Prairie = 6,
    Fourrage = 7,
    Jachere = 8,
    Sarclee = 9,
    Vigne = 10,
    Verger = 11,
}

/// Nombre de familles, « aucune » comprise.
pub const CULTURES: usize = 12;

impl Culture {
    pub fn de_code(code: u8) -> Self {
        use Culture::*;
        [
            Aucune, Cereale, Mais, Colza, Tournesol, Lin, Prairie, Fourrage, Jachere, Sarclee,
            Vigne, Verger,
        ]
        .get(usize::from(code))
        .copied()
        .unwrap_or(Aucune)
    }
}

/// Famille d'après les attributs du RPG (`code_group`, puis `code_cultu` pour le groupe « divers »).
pub fn culture(code_cultu: &str, code_group: &str) -> Culture {
    use Culture::*;
    match code_group {
        "1" | "3" | "4" | "14" => Cereale,
        "2" | "26" => Mais,
        "5" | "7" => Colza,
        "6" => Tournesol,
        "8" | "15" | "16" => Fourrage,
        "9" => Lin,
        "11" => Jachere,
        "17" | "18" | "19" => Prairie,
        "20" | "22" | "23" | "27" => Verger,
        "21" => Vigne,
        "24" | "25" => Sarclee,
        _ if code_cultu.starts_with("BT") || code_cultu.starts_with("PT") => Sarclee,
        _ => Jachere,
    }
}

/// Ce que le sol dessine pour une culture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Motif {
    /// Terre travaillée, sillons.
    Labour = 0,
    /// Jeunes rangs verts sur la terre.
    Semis = 1,
    /// Couvert dense et vert.
    Couvert = 2,
    /// En fleur.
    Fleur = 3,
    /// Mûr sur pied.
    Mur = 4,
    /// Chaumes et andains.
    Chaume = 5,
    /// Herbe.
    Herbe = 6,
    /// Rangs de vigne espacés, sol nu ou enherbé entre eux.
    Vignoble = 7,
}

/// Couleur (linéaire) et motif d'une culture au mois `mois` (1 à 12).
pub fn apparence(c: Culture, mois: u32) -> ([f32; 3], Motif) {
    use Motif::*;
    const TERRE: [f32; 3] = [0.115, 0.078, 0.048];
    const LEVEE: [f32; 3] = [0.095, 0.100, 0.045];
    const VERT: [f32; 3] = [0.062, 0.125, 0.028];
    const VERT_SOMBRE: [f32; 3] = [0.042, 0.095, 0.022];
    const PRE: [f32; 3] = [0.085, 0.130, 0.035];
    const PRE_SEC: [f32; 3] = [0.170, 0.160, 0.060];
    const CHAUME: [f32; 3] = [0.300, 0.225, 0.100];
    const DORE: [f32; 3] = [0.380, 0.260, 0.068];
    const SEC: [f32; 3] = [0.210, 0.150, 0.065];
    let mois = mois.clamp(1, 12);
    match c {
        Culture::Aucune => (PRE, Herbe),
        // Blé et orge d'hiver : semis d'octobre, moisson en juillet ou août.
        Culture::Cereale => match mois {
            3..=5 => (VERT, Couvert),
            6 => ([0.170, 0.185, 0.050], Mur),
            7 => (DORE, Mur),
            8 => (CHAUME, Chaume),
            9 => (TERRE, Labour),
            _ => (LEVEE, Semis),
        },
        Culture::Colza => match mois {
            4 | 5 => ([0.520, 0.430, 0.018], Fleur),
            6 => ([0.140, 0.150, 0.045], Mur),
            7 => (SEC, Chaume),
            8 => (TERRE, Labour),
            9 | 10 => (LEVEE, Semis),
            _ => (VERT_SOMBRE, Couvert),
        },
        Culture::Mais => match mois {
            5 => (TERRE, Semis),
            6 => (LEVEE, Semis),
            7..=9 => (VERT_SOMBRE, Couvert),
            10 => (SEC, Mur),
            11 => (CHAUME, Chaume),
            _ => (TERRE, Labour),
        },
        Culture::Tournesol => match mois {
            5 | 6 => (LEVEE, Semis),
            7 => ([0.400, 0.290, 0.022], Fleur),
            8 => ([0.085, 0.070, 0.030], Mur),
            9 => (SEC, Mur),
            10 => (SEC, Chaume),
            _ => (TERRE, Labour),
        },
        // Lin textile : fleur bleue en juin, roui en andains en juillet et août.
        Culture::Lin => match mois {
            4 => (LEVEE, Semis),
            5 => (VERT, Couvert),
            6 => ([0.110, 0.175, 0.230], Fleur),
            7 | 8 => ([0.200, 0.135, 0.070], Chaume),
            _ => (TERRE, Labour),
        },
        Culture::Prairie => match mois {
            7 | 8 => (PRE_SEC, Herbe),
            _ => (PRE, Herbe),
        },
        Culture::Fourrage => match mois {
            11 | 12 | 1 | 2 => (LEVEE, Herbe),
            _ => (VERT_SOMBRE, Couvert),
        },
        Culture::Jachere => match mois {
            7..=9 => (PRE_SEC, Herbe),
            _ => ([0.100, 0.115, 0.045], Herbe),
        },
        Culture::Sarclee => match mois {
            5 => (LEVEE, Semis),
            6..=9 => (VERT, Couvert),
            10 => (LEVEE, Semis),
            _ => (TERRE, Labour),
        },
        Culture::Vigne => match mois {
            4 => (LEVEE, Vignoble),
            5..=9 => (VERT, Vignoble),
            // Feuillage d'automne.
            10 => ([0.200, 0.120, 0.025], Vignoble),
            _ => (SEC, Vignoble),
        },
        // Un verger est un pré sous des arbres (les arbres sont plantés à part, d'après la carte au mètre).
        Culture::Verger => (PRE, Herbe),
    }
}

/// La plante debout d'une culture au mois `mois` : hauteur (m ; 0 = sol nu), largeur des brins (fois celle de l'herbe)
/// et écart entre rangs (m ; 0 = semée à plein). Valeurs d'habillage, NON VÉRIFIÉES.
pub fn plante(c: Culture, mois: u32) -> [f32; 3] {
    let mois = mois.clamp(1, 12);
    let (h, largeur, rang) = match c {
        Culture::Aucune => (0.25, 1.0, 0.0),
        Culture::Cereale => match mois {
            3 => (0.15, 1.0, 0.0),
            4 => (0.3, 1.0, 0.0),
            5 => (0.6, 1.1, 0.0),
            6 | 7 => (0.8, 1.2, 0.0),
            8 => (0.14, 0.8, 0.45),
            9 => (0.0, 1.0, 0.0),
            _ => (0.08, 0.8, 0.0),
        },
        Culture::Colza => match mois {
            4..=6 => (1.2, 1.6, 0.0),
            7 => (0.2, 0.9, 0.45),
            8 => (0.0, 1.0, 0.0),
            9 | 10 => (0.1, 1.4, 0.0),
            _ => (0.25, 1.8, 0.0),
        },
        Culture::Mais => match mois {
            5 => (0.1, 2.0, 0.8),
            6 => (0.5, 3.0, 0.8),
            7 => (1.6, 3.6, 0.8),
            8..=10 => (2.2, 3.6, 0.8),
            11 => (0.25, 1.2, 0.8),
            _ => (0.0, 1.0, 0.0),
        },
        Culture::Tournesol => match mois {
            5 => (0.1, 2.0, 0.75),
            6 => (0.5, 3.0, 0.75),
            7..=9 => (1.4, 3.6, 0.75),
            10 => (0.2, 1.2, 0.75),
            _ => (0.0, 1.0, 0.0),
        },
        Culture::Lin => match mois {
            4 => (0.08, 0.7, 0.0),
            5 => (0.4, 0.7, 0.0),
            6 => (0.85, 0.7, 0.0),
            7 | 8 => (0.06, 1.0, 0.0),
            _ => (0.0, 1.0, 0.0),
        },
        Culture::Prairie => match mois {
            7 | 8 => (0.2, 1.0, 0.0),
            _ => (0.32, 1.0, 0.0),
        },
        Culture::Fourrage => match mois {
            11 | 12 | 1 | 2 => (0.12, 1.2, 0.0),
            _ => (0.4, 1.4, 0.0),
        },
        Culture::Jachere => match mois {
            5..=9 => (0.5, 1.0, 0.0),
            _ => (0.2, 1.0, 0.0),
        },
        Culture::Sarclee => match mois {
            5 => (0.1, 2.5, 0.5),
            6..=9 => (0.4, 4.0, 0.5),
            10 => (0.25, 3.0, 0.5),
            _ => (0.0, 1.0, 0.0),
        },
        Culture::Vigne => match mois {
            4 => (0.3, 2.0, 2.0),
            5..=10 => (1.1, 3.0, 2.0),
            _ => (0.6, 1.0, 2.0),
        },
        Culture::Verger => (0.15, 1.0, 0.0),
    };
    [h, largeur, rang]
}

/// Ce qu'un champ change aux thermiques au mois `mois` : la terre nue et les chaumes chauffent fort, les cultures
/// vertes et les prés moins (FAA AC 00-6A ch. 16 : labours et chaumes parmi les bonnes sources). Valeurs de réglage,
/// NON VÉRIFIÉES.
pub fn ecart_thermique(c: Culture, mois: u32) -> f64 {
    if c == Culture::Aucune {
        return 0.0;
    }
    match apparence(c, mois).1 {
        Motif::Labour | Motif::Chaume => 0.25,
        Motif::Mur => 0.12,
        Motif::Semis | Motif::Vignoble => 0.08,
        Motif::Fleur => -0.05,
        Motif::Couvert | Motif::Herbe => -0.1,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parcelle {
    pub culture: Culture,
    /// Anneaux : l'extérieur, puis les trous.
    pub anneaux: Vec<Vec<[f64; 2]>>,
}

/// Charge les parcelles d'un dossier `parcelles/` ; absent ou illisible, la liste est vide (elles sont facultatives).
pub fn charger(dir: &Path) -> Vec<Parcelle> {
    if !dir.is_dir() {
        return Vec::new();
    }
    let lu = load_layer(
        dir,
        |f, out: &mut Vec<Parcelle>, info| {
            let c = culture(
                f.text("code_cultu").unwrap_or_default(),
                f.text("code_group").unwrap_or_default(),
            );
            out.extend(read_polygons(f, info).into_iter().map(|anneaux| Parcelle {
                culture: c,
                anneaux,
            }));
        },
        |_| None,
    );
    match lu {
        Ok((v, _)) => v,
        Err(e) => {
            eprintln!("parcelles illisibles : {e}");
            Vec::new()
        }
    }
}

/// Distance à la bordure (m) notée au plus dans la carte.
pub const BORD_MAX_M: f64 = 15.0;

/// Carte carrée centrée sur le terrain, quatre octets par case : culture, sens du travail (0 à 180°), hasard propre à la
/// parcelle, distance à la bordure. La première ligne est au nord.
#[derive(Clone, Debug)]
pub struct CarteParcelles {
    /// Côté (m).
    pub cote: f64,
    /// Cases par côté.
    pub n: usize,
    /// Deux octets par case, à lire comme un entier de 16 bits (petit-boutiste) : bits 0–3 culture, 4–8 sens du travail
    /// (32 pas sur un demi-tour), 9–11 hasard de la parcelle, 12–15 distance au bord en mètres (15 au-delà).
    pub donnees: Vec<u8>,
}

/// Sens dominant des bords d'un contour (radians, de 0 à π depuis l'est) : le plus long côté donne le sens du travail.
pub fn sens(anneau: &[[f64; 2]]) -> f64 {
    let (mut c, mut s) = (0.0, 0.0);
    for i in 0..anneau.len() {
        let (a, b) = (anneau[i], anneau[(i + 1) % anneau.len()]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = dx.hypot(dy);
        // Angle doublé : un bord et son opposé comptent pareil ; les longs bords pèsent bien plus.
        let t = 2.0 * dy.atan2(dx);
        c += long * long * t.cos();
        s += long * long * t.sin();
    }
    (0.5 * s.atan2(c)).rem_euclid(std::f64::consts::PI)
}

impl CarteParcelles {
    pub fn new(parcelles: &[Parcelle], cote: f64, n: usize) -> Self {
        let pas = cote / n as f64;
        let mut donnees = vec![0u8; n * n * 2];
        // Distance au bord au maximum partout.
        for d in donnees.iter_mut().skip(1).step_by(2) {
            *d = 0xF0;
        }
        // Centre de la case (i, j) : j = 0 au nord.
        let x = |i: usize| -cote * 0.5 + (i as f64 + 0.5) * pas;
        let y = |j: usize| cote * 0.5 - (j as f64 + 0.5) * pas;
        let borne = |v: f64| (v.floor().max(0.0) as usize).min(n);
        for (k, p) in parcelles.iter().enumerate() {
            let Some(dehors) = p.anneaux.first() else {
                continue;
            };
            let angle = (sens(dehors) / std::f64::consts::PI * 32.0).round() as u16 % 32;
            let hasard = (fg_base::splitmix64(k as u64 + 1) >> 61) as u16;
            let [bas_mot, haut_mot] = (p.culture as u16 | angle << 4 | hasard << 9).to_le_bytes();
            let (mut bas, mut haut) = (f64::MAX, f64::MIN);
            for q in dehors {
                bas = bas.min(q[1]);
                haut = haut.max(q[1]);
            }
            // Remplissage ligne par ligne (règle pair-impair, trous compris).
            let (j0, j1) = (
                borne((cote * 0.5 - haut) / pas),
                borne((cote * 0.5 - bas) / pas + 1.0),
            );
            let mut croix = Vec::new();
            for j in j0..j1 {
                let yj = y(j);
                croix.clear();
                for a in &p.anneaux {
                    for i in 0..a.len() {
                        let (u, v) = (a[i], a[(i + 1) % a.len()]);
                        if (u[1] > yj) != (v[1] > yj) {
                            croix.push(u[0] + (yj - u[1]) / (v[1] - u[1]) * (v[0] - u[0]));
                        }
                    }
                }
                croix.sort_by(f64::total_cmp);
                for paire in croix.as_chunks::<2>().0 {
                    let i0 = borne((paire[0] + cote * 0.5) / pas + 0.5);
                    let i1 = borne((paire[1] + cote * 0.5) / pas + 0.5);
                    for i in i0..i1 {
                        let c = (j * n + i) * 2;
                        donnees[c] = bas_mot;
                        donnees[c + 1] = (donnees[c + 1] & 0xF0) | haut_mot;
                    }
                }
            }
            // Distance aux bords, tamponnée autour de chaque côté.
            for a in &p.anneaux {
                for i in 0..a.len() {
                    let (u, v) = (a[i], a[(i + 1) % a.len()]);
                    let (dx, dy) = (v[0] - u[0], v[1] - u[1]);
                    let l2 = (dx * dx + dy * dy).max(1e-9);
                    let i0 = borne((u[0].min(v[0]) - BORD_MAX_M + cote * 0.5) / pas);
                    let i1 = borne((u[0].max(v[0]) + BORD_MAX_M + cote * 0.5) / pas + 1.0);
                    let j0 = borne((cote * 0.5 - u[1].max(v[1]) - BORD_MAX_M) / pas);
                    let j1 = borne((cote * 0.5 - u[1].min(v[1]) + BORD_MAX_M) / pas + 1.0);
                    for j in j0..j1 {
                        for i in i0..i1 {
                            let (px, py) = (x(i), y(j));
                            let t = (((px - u[0]) * dx + (py - u[1]) * dy) / l2).clamp(0.0, 1.0);
                            let d = (px - u[0] - t * dx).hypot(py - u[1] - t * dy);
                            let code = d.round().min(BORD_MAX_M) as u8;
                            let c = (j * n + i) * 2 + 1;
                            donnees[c] = (donnees[c] & 0x0F) | ((donnees[c] >> 4).min(code) << 4);
                        }
                    }
                }
            }
        }
        Self { cote, n, donnees }
    }

    /// Culture au point (x est, y nord) du repère local.
    pub fn culture_en(&self, x: f64, y: f64) -> Culture {
        let pas = self.cote / self.n as f64;
        let i = ((x + self.cote * 0.5) / pas).floor();
        let j = ((self.cote * 0.5 - y) / pas).floor();
        let dans = |v: f64| (0.0..self.n as f64).contains(&v);
        if dans(i) && dans(j) {
            Culture::de_code(self.donnees[(j as usize * self.n + i as usize) * 2] & 0x0F)
        } else {
            Culture::Aucune
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(x: f64, y: f64, l: f64, h: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + l, y], [x + l, y + h], [x, y + h]]
    }

    #[test]
    fn les_codes_du_registre_donnent_la_bonne_famille() {
        assert_eq!(culture("BTH", "1"), Culture::Cereale);
        assert_eq!(culture("ORH", "3"), Culture::Cereale);
        assert_eq!(culture("CZH", "5"), Culture::Colza);
        assert_eq!(culture("LIF", "9"), Culture::Lin);
        assert_eq!(culture("PPH", "18"), Culture::Prairie);
        assert_eq!(culture("JAC", "11"), Culture::Jachere);
        assert_eq!(culture("BTA", "28"), Culture::Sarclee);
        assert_eq!(culture("SNE", "28"), Culture::Jachere);
    }

    #[test]
    fn le_champ_se_remplit_son_sens_suit_le_long_cote_et_ses_trous_restent_vides() {
        let champ = Parcelle {
            culture: Culture::Lin,
            anneaux: vec![
                rectangle(-200.0, -50.0, 400.0, 100.0),
                rectangle(-20.0, -20.0, 40.0, 40.0),
            ],
        };
        let couche = sens(&champ.anneaux[0]);
        // 0 et 180° sont le même sens.
        assert!(couche.min(std::f64::consts::PI - couche) < 1e-6, "{couche}");
        let debout = rectangle(0.0, 0.0, 100.0, 400.0);
        assert!((sens(&debout) - std::f64::consts::FRAC_PI_2).abs() < 1e-6);
        let carte = CarteParcelles::new(&[champ], 1_000.0, 200);
        assert_eq!(carte.culture_en(100.0, 0.0), Culture::Lin);
        assert_eq!(carte.culture_en(0.0, 0.0), Culture::Aucune);
        assert_eq!(carte.culture_en(0.0, 200.0), Culture::Aucune);
        // Au nord du centre, donc dans la moitié haute de l'image.
        assert_eq!(carte.culture_en(100.0, 40.0), Culture::Lin);
        let bord = |x: f64, y: f64| {
            let i = ((x + 500.0) / 5.0) as usize;
            let j = ((500.0 - y) / 5.0) as usize;
            f64::from(carte.donnees[(j * 200 + i) * 2 + 1] >> 4)
        };
        let mot = |x: f64, y: f64| {
            let c = (((500.0 - y) / 5.0) as usize * 200 + ((x + 500.0) / 5.0) as usize) * 2;
            u16::from_le_bytes([carte.donnees[c], carte.donnees[c + 1]])
        };
        // Culture et sens (0 ou 180° : le même) se relisent dans le mot de 16 bits.
        assert_eq!(mot(100.0, 0.0) & 15, Culture::Lin as u16);
        assert_eq!((mot(100.0, 0.0) >> 4) & 31, 0);
        assert!(bord(100.0, 46.0) < 5.0, "{}", bord(100.0, 46.0));
        assert!(bord(100.0, 1.0) >= 15.0);
    }

    #[test]
    fn le_colza_fleurit_en_avril_et_les_chaumes_chauffent() {
        assert_eq!(apparence(Culture::Colza, 4).1, Motif::Fleur);
        // Pas de sillons sous les pommiers ; la vigne a ses rangs larges.
        assert_eq!(apparence(Culture::Verger, 6).1, Motif::Herbe);
        assert_eq!(apparence(Culture::Vigne, 6).1, Motif::Vignoble);
        assert_eq!(plante(Culture::Vigne, 6)[2], 2.0);
        assert_eq!(apparence(Culture::Cereale, 8).1, Motif::Chaume);
        assert!(ecart_thermique(Culture::Cereale, 8) > ecart_thermique(Culture::Cereale, 4));
        assert_eq!(ecart_thermique(Culture::Aucune, 8), 0.0);
        assert!(plante(Culture::Mais, 9)[0] > 2.0);
        assert_eq!(plante(Culture::Cereale, 9)[0], 0.0);
    }
}
