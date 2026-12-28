//! La physique des nuages : un **sondage** (température, humidité, vent avec la hauteur) et une **parcelle qui monte**.
//!
//! Rien n'est dessiné à la main : la hauteur, la largeur, la vitesse, l'eau liquide, la pluie et l'inclinaison d'un nuage
//! sortent de l'intégration d'un panache entraînant dans l'air du jour. Un couvercle d'inversion donne de petits cumulus
//! plats ; un air instable et humide en altitude donne des tours, puis des cumulonimbus qui butent sur la tropopause.
//!
//! Sources : pression de vapeur saturante, Bolton 1980 (Mon. Wea. Rev. 108, 1046) ; élargissement et entraînement d'un
//! panache, Morton, Taylor & Turner 1956 (Proc. R. Soc. A 234, 1) ; vitesse verticale d'une parcelle, Simpson & Wiggert
//! 1969 (Mon. Wea. Rev. 97, 471) ; indice de tornade STP, Thompson et al. 2003 (Wea. Forecasting 18, 1243) ; déplacement
//! d'un orage, Bunkers et al. 2000 (Wea. Forecasting 15, 61).
//!
//! **Hypothèses** (non calées sur des mesures) : couche mélangée parfaite sous `zi`, humidité constante au-dessus, eau
//! précipitant au-delà de 2 g/kg, glace ignorée.

pub(crate) const G: f64 = 9.81;
const CP: f64 = 1_005.0;
const LV: f64 = 2.5e6;
const RD: f64 = 287.0;
/// Pas vertical de l'intégration (m) et plafond (m au-dessus du sol).
pub const PAS: f64 = 100.0;
const NIVEAUX: usize = 161;
/// Eau liquide au-delà de laquelle elle tombe en pluie (kg/kg).
const EAU_MAX: f64 = 0.002;

/// Ce que le ciel du jour ajoute aux conditions de la couche convective.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ciel {
    /// Température au sol (°C).
    pub t_sol: f64,
    /// Saut de température de l'inversion au sommet de la couche (K) : le « couvercle ».
    pub inversion: f64,
    /// Décroissance de la température dans l'atmosphère libre (K/km) : plus elle est forte, plus l'air est instable.
    pub gradient: f64,
    /// Humidité relative au-dessus de la couche (0..1).
    pub humidite: f64,
    /// Hauteur de la tropopause au-dessus du sol (m).
    pub tropopause: f64,
    /// Vent mesuré ou prévu à 1, 3 et 9 km (est, nord, m/s) ; sinon cisaillement linéaire simple.
    pub vent_haut: Option<[(f64, f64); 3]>,
}

impl Default for Ciel {
    fn default() -> Self {
        Self {
            t_sol: 22.0,
            inversion: 3.0,
            gradient: 6.5,
            humidite: 0.35,
            tropopause: 11_000.0,
            vent_haut: None,
        }
    }
}

/// Vent (est, nord) à la hauteur `z`, depuis le vent à 10 m et le profil éventuel.
pub fn vent(vent_sol: (f64, f64), ciel: &Ciel, z: f64) -> (f64, f64) {
    let z = z.max(0.0);
    let Some([a, b, c]) = ciel.vent_haut else {
        // Cisaillement linéaire simple : +50 % à 3 000 m.
        let f = 1.0 + 0.5 * (z / 3_000.0).min(1.5);
        return (vent_sol.0 * f, vent_sol.1 * f);
    };
    let points = [(0.0, vent_sol), (1_000.0, a), (3_000.0, b), (9_000.0, c)];
    for w in points.windows(2) {
        let ((z0, v0), (z1, v1)) = (w[0], w[1]);
        if z <= z1 {
            let k = (z - z0) / (z1 - z0);
            return (v0.0 + (v1.0 - v0.0) * k, v0.1 + (v1.1 - v0.1) * k);
        }
    }
    c
}

/// Rapport de mélange saturant (kg/kg) à `t` kelvins sous `p` pascals.
pub fn saturation(t: f64, p: f64) -> f64 {
    let tc = t - 273.15;
    let es = 611.2 * libm::exp(17.67 * tc / (tc + 243.5));
    0.622 * es / (p - es).max(1.0)
}

/// L'air du jour, niveau par niveau.
#[derive(Clone, Debug, PartialEq)]
pub struct Sondage {
    t: Vec<f64>,
    p: Vec<f64>,
    q: Vec<f64>,
    /// Humidité de la couche mélangée (kg/kg) et niveau de condensation (m).
    q_sol: f64,
    pub base: f64,
    pub zi: f64,
}

impl Sondage {
    pub fn new(zi: f64, lcl: f64, ciel: &Ciel) -> Self {
        let t_sol = ciel.t_sol + 273.15;
        let p_sol = 101_325.0;
        // Le point de rosée se déduit du niveau de condensation (125 m par degré d'écart).
        let q_sol = saturation(t_sol - lcl.clamp(0.0, 6_000.0) / 125.0, p_sol);
        let t_zi = t_sol - 0.0098 * zi;
        let mut t = Vec::with_capacity(NIVEAUX);
        let mut p = Vec::with_capacity(NIVEAUX);
        let mut q = Vec::with_capacity(NIVEAUX);
        let mut pression = p_sol;
        for i in 0..NIVEAUX {
            let z = i as f64 * PAS;
            let temperature = if z <= zi {
                t_sol - 0.0098 * z
            } else if z <= zi + 200.0 {
                t_zi + (ciel.inversion - 0.0098 * 200.0) * (z - zi) / 200.0
            } else {
                let dessus = t_zi + ciel.inversion - 0.0098 * 200.0;
                dessus - ciel.gradient * (z.min(ciel.tropopause) - zi - 200.0).max(0.0) / 1_000.0
            };
            if i > 0 {
                pression *= libm::exp(-G * PAS / (RD * temperature));
            }
            let humidite = if z <= zi {
                q_sol
            } else {
                (ciel.humidite * saturation(temperature, pression)).min(q_sol)
            };
            t.push(temperature);
            p.push(pression);
            q.push(humidite);
        }
        Self {
            t,
            p,
            q,
            q_sol,
            base: lcl,
            zi,
        }
    }

    fn a(&self, v: &[f64], z: f64) -> f64 {
        let x = (z / PAS).clamp(0.0, (NIVEAUX - 1) as f64);
        let i = (x as usize).min(NIVEAUX - 2);
        v[i] + (v[i + 1] - v[i]) * (x - i as f64)
    }

    /// Température (K) de l'air environnant à la hauteur `z`.
    pub fn temperature(&self, z: f64) -> f64 {
        self.a(&self.t, z)
    }

    /// Température d'une parcelle d'énergie `h` et d'eau totale `qt` au niveau `z` sous la pression `p` (méthode de
    /// Newton depuis `t`, la température sèche en secours).
    fn parcelle(h: f64, qt: f64, z: f64, p: f64) -> f64 {
        let seche = (h - G * z - LV * qt) / CP;
        if saturation(seche, p) >= qt {
            return seche;
        }
        // Saturée : la fonction est croissante et convexe, partir d'en haut converge sans osciller.
        let mut t = (h - G * z) / CP;
        for _ in 0..12 {
            let qs = saturation(t, p);
            let f = CP * t + G * z + LV * qt.min(qs) - h;
            let u = t - 273.15 + 243.5;
            let pente = CP
                + if qs < qt {
                    LV * qs * 17.67 * 243.5 / (u * u)
                } else {
                    0.0
                };
            let pas = f / pente;
            t -= pas;
            if pas.abs() < 0.005 {
                break;
            }
        }
        t
    }

    /// Énergie potentielle disponible (J/kg) d'une parcelle partie du sol, sans mélange.
    pub fn cape(&self) -> f64 {
        let h = CP * self.t[0] + LV * self.q_sol;
        let mut cape = 0.0;
        for i in 1..NIVEAUX {
            let z = i as f64 * PAS;
            let t = Self::parcelle(h, self.q_sol, z, self.p[i]);
            let qv = self.q_sol.min(saturation(t, self.p[i]));
            let b = G * (t * (1.0 + 0.61 * qv) / (self.t[i] * (1.0 + 0.61 * self.q[i])) - 1.0);
            if b > 0.0 {
                cape += b * PAS;
            }
        }
        cape
    }

    /// Fait monter un panache parti de la base avec un rayon `r0` (m) et une vitesse `w0` (m/s).
    pub fn colonne(&self, r0: f64, w0: f64, vent_a: impl Fn(f64) -> (f64, f64)) -> Colonne {
        let base = self.base.max(PAS);
        let r0 = r0.max(30.0);
        let q_base = self.q_sol + 0.0004;
        let mut h = CP * self.temperature(base) + G * base + LV * q_base + CP * 0.6;
        let mut qt = q_base;
        let mut w2 = w0.max(0.5) * w0.max(0.5);
        let vent_base = vent_a(base);
        let (mut dx, mut dy) = (0.0, 0.0);
        let mut duree = 0.0;
        let mut niveaux = vec![Niveau {
            z: base,
            rayon: r0,
            w: w2.sqrt(),
            eau: 0.0,
            dx,
            dy,
            t: 0.0,
        }];
        let mut pluie = 0.0;
        let mut z = base;
        let mut t_sommet = self.temperature(base);
        while z + PAS <= (NIVEAUX - 1) as f64 * PAS {
            z += PAS;
            let rayon = (r0 + 0.12 * (z - base)).min(2.5 * r0);
            // Entraînement : le panache avale de l'air ambiant d'autant plus vite qu'il est étroit.
            let e = (0.2 / rayon).min(0.004);
            let (te, qe, p) = (self.a(&self.t, z), self.a(&self.q, z), self.a(&self.p, z));
            let h_env = CP * te + G * z + LV * qe;
            h -= e * PAS * (h - h_env);
            qt -= e * PAS * (qt - qe);
            let t = Self::parcelle(h, qt, z, p);
            let qv = qt.min(saturation(t, p));
            let mut eau = (qt - qv).max(0.0);
            if eau > EAU_MAX {
                let tombe = eau - EAU_MAX;
                pluie += tombe;
                qt -= tombe;
                eau = EAU_MAX;
            }
            let b = G * (t * (1.0 + 0.61 * qv) / (te * (1.0 + 0.61 * qe)) - 1.0 - eau);
            w2 += 2.0 * PAS * (b / 1.5 - e * w2);
            if w2 <= 0.0 {
                break;
            }
            let w = w2.sqrt().min(60.0);
            // L'air qui monte garde l'élan d'en bas : le sommet traîne sous le vent quand le vent forcit avec la hauteur.
            let (vx, vy) = vent_a(z);
            let pente = PAS / w.max(2.0);
            dx += ((vx - vent_base.0) * pente).clamp(-PAS * 1.5, PAS * 1.5);
            dy += ((vy - vent_base.1) * pente).clamp(-PAS * 1.5, PAS * 1.5);
            duree += PAS / w.max(0.8);
            t_sommet = t;
            niveaux.push(Niveau {
                z,
                rayon,
                w,
                eau,
                dx,
                dy,
                t: duree,
            });
        }
        Colonne {
            niveaux,
            pluie: pluie * 1_000.0,
            t_sommet: t_sommet - 273.15,
        }
    }
}

/// Une tranche de nuage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Niveau {
    /// Hauteur au-dessus du sol (m).
    pub z: f64,
    pub rayon: f64,
    pub w: f64,
    /// Eau liquide (kg/kg).
    pub eau: f64,
    /// Décalage horizontal par rapport à la base (m).
    pub dx: f64,
    pub dy: f64,
    /// Temps mis par l'air pour arriver là depuis la base (s) : le nuage se développe à cette vitesse.
    pub t: f64,
}

/// Le résultat de la montée.
#[derive(Clone, Debug, PartialEq)]
pub struct Colonne {
    pub niveaux: Vec<Niveau>,
    /// Eau précipitée le long de la montée (g/kg).
    pub pluie: f64,
    /// Température au sommet (°C).
    pub t_sommet: f64,
}

impl Colonne {
    pub fn base(&self) -> f64 {
        self.niveaux.first().map_or(0.0, |n| n.z)
    }

    pub fn sommet(&self) -> f64 {
        self.niveaux.last().map_or(0.0, |n| n.z)
    }

    pub fn w_max(&self) -> f64 {
        self.niveaux.iter().map(|n| n.w).fold(0.0, f64::max)
    }

    /// Tranche à la hauteur `z`, bornée à la colonne.
    pub fn a(&self, z: f64) -> Niveau {
        let n = &self.niveaux;
        let i = (((z - self.base()) / PAS).max(0.0) as usize).min(n.len() - 1);
        let (a, b) = (n[i], n[(i + 1).min(n.len() - 1)]);
        let k = if b.z > a.z {
            ((z - a.z) / (b.z - a.z)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let l = |x: f64, y: f64| x + (y - x) * k;
        Niveau {
            z: l(a.z, b.z),
            rayon: l(a.rayon, b.rayon),
            w: l(a.w, b.w),
            eau: l(a.eau, b.eau),
            dx: l(a.dx, b.dx),
            dy: l(a.dy, b.dy),
            t: l(a.t, b.t),
        }
    }

    /// Sommet atteint après `age` secondes de développement.
    pub fn sommet_a(&self, age: f64) -> f64 {
        self.niveaux
            .iter()
            .take_while(|n| n.t <= age.max(0.0))
            .last()
            .map_or(self.base(), |n| n.z)
    }
}

/// Espèce de cumulus, tirée de sa hauteur et de la température de son sommet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Genre {
    #[default]
    Humilis,
    Mediocris,
    Congestus,
    Cumulonimbus,
}

impl Genre {
    pub fn de(epaisseur: f64, t_sommet: f64) -> Self {
        if epaisseur > 4_500.0 && t_sommet < -20.0 {
            Self::Cumulonimbus
        } else if epaisseur > 2_000.0 {
            Self::Congestus
        } else if epaisseur > 600.0 {
            Self::Mediocris
        } else {
            Self::Humilis
        }
    }
}

/// Indice de tornade (STP, couche fixe) : au-dessus de 1, les tornades fortes deviennent possibles.
pub fn indice_tornade(cape: f64, lcl: f64, vent_a: impl Fn(f64) -> (f64, f64)) -> f64 {
    let (u0, v0) = vent_a(10.0);
    let (u6, v6) = vent_a(6_000.0);
    let cisaillement = (u6 - u0).hypot(v6 - v0);
    // Déplacement de l'orage (Bunkers) : vent moyen 0-6 km, décalé de 7,5 m/s à droite du cisaillement.
    let (mut mu, mut mv) = (0.0, 0.0);
    for i in 0..=12 {
        let (u, v) = vent_a(500.0 * f64::from(i));
        mu += u / 13.0;
        mv += v / 13.0;
    }
    let k = if cisaillement > 0.1 {
        7.5 / cisaillement
    } else {
        0.0
    };
    let (cx, cy) = (mu + (v6 - v0) * k, mv - (u6 - u0) * k);
    // Hélicité relative à l'orage sur le premier kilomètre.
    let mut srh = 0.0;
    for i in 0..10 {
        let (u1, v1) = vent_a(100.0 * f64::from(i));
        let (u2, v2) = vent_a(100.0 * f64::from(i + 1));
        srh += (u2 - cx) * (v1 - cy) - (u1 - cx) * (v2 - cy);
    }
    let bwd = if cisaillement < 12.5 {
        0.0
    } else {
        (cisaillement / 20.0).min(1.5)
    };
    (cape / 1_500.0).max(0.0)
        * ((2_000.0 - lcl) / 1_000.0).clamp(0.0, 1.0)
        * (srh / 150.0).max(0.0)
        * bwd
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calme(_: f64) -> (f64, f64) {
        (0.0, 0.0)
    }

    fn orageux() -> Ciel {
        Ciel {
            t_sol: 30.0,
            inversion: 0.3,
            gradient: 7.5,
            humidite: 0.7,
            ..Ciel::default()
        }
    }

    #[test]
    fn un_couvercle_donne_des_cumulus_plats_et_l_instabilite_des_tours() {
        let beau = Sondage::new(1_800.0, 1_500.0, &Ciel::default()).colonne(250.0, 2.0, calme);
        let e = beau.sommet() - beau.base();
        assert!((100.0..1_500.0).contains(&e), "beau temps : {e} m");
        let orage = Sondage::new(2_000.0, 1_200.0, &orageux()).colonne(1_500.0, 4.0, calme);
        let e = orage.sommet() - orage.base();
        assert!(e > 6_000.0, "orage : {e} m, {} °C", orage.t_sommet);
        assert!(orage.pluie > 1.0 && orage.w_max() > 10.0);
        assert_eq!(Genre::de(e, orage.t_sommet), Genre::Cumulonimbus);
    }

    #[test]
    fn l_air_sec_en_altitude_et_l_inversion_rabaissent_le_sommet() {
        let haut = |c: Ciel| {
            Sondage::new(2_000.0, 1_200.0, &c)
                .colonne(700.0, 3.0, calme)
                .sommet()
        };
        let base = haut(orageux());
        assert!(
            haut(Ciel {
                humidite: 0.1,
                ..orageux()
            }) < base
        );
        assert!(
            haut(Ciel {
                inversion: 5.0,
                ..orageux()
            }) < base
        );
    }

    #[test]
    fn un_panache_large_monte_plus_haut_qu_un_panache_etroit() {
        let s = Sondage::new(2_000.0, 1_200.0, &orageux());
        assert!(s.colonne(1_500.0, 3.0, calme).sommet() > s.colonne(100.0, 3.0, calme).sommet());
    }

    #[test]
    fn le_cisaillement_penche_le_nuage_sous_le_vent() {
        let s = Sondage::new(2_000.0, 1_200.0, &orageux());
        let droit = s.colonne(1_000.0, 3.0, calme);
        let penche = s.colonne(1_000.0, 3.0, |z| (z / 500.0, 0.0));
        assert_eq!(droit.niveaux.last().map(|n| n.dx), Some(0.0));
        assert!(penche.niveaux.last().is_some_and(|n| n.dx > 500.0));
    }

    #[test]
    fn le_nuage_se_developpe_avec_le_temps() {
        let c = Sondage::new(2_000.0, 1_200.0, &orageux()).colonne(1_500.0, 4.0, calme);
        assert_eq!(c.sommet_a(0.0), c.base());
        assert!(c.sommet_a(300.0) < c.sommet_a(900.0));
        assert_eq!(c.sommet_a(1e6), c.sommet());
    }

    #[test]
    fn l_indice_de_tornade_demande_instabilite_et_vent_qui_tourne() {
        let s = Sondage::new(2_000.0, 800.0, &orageux());
        assert!(s.cape() > 1_000.0, "{}", s.cape());
        // Vent qui tourne et forcit avec la hauteur (hélice à droite).
        let tournant = |z: f64| {
            let a = (z / 3_000.0).min(1.0) * std::f64::consts::FRAC_PI_2;
            let v = 8.0 + 20.0 * (z / 6_000.0).min(1.0);
            (v * a.sin(), v * a.cos())
        };
        assert!(indice_tornade(s.cape(), 800.0, tournant) > 1.0);
        assert_eq!(indice_tornade(s.cape(), 800.0, calme), 0.0);
        assert_eq!(indice_tornade(s.cape(), 2_500.0, tournant), 0.0);
    }
}
