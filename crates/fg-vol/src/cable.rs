//! Câble de remorquage : chaîne de masses reliées par des ressorts-amortisseurs qui ne travaillent qu'en traction
//! (un câble mou ne pousse pas), avec pesanteur, traînée de l'air, faible maillon et largage (ADR 0005 §4).
//!
//! Les deux extrémités sont **imposées** (position et vitesse) par les corps qu'elles relient : le solveur rend la
//! force exercée par le câble sur chacun, à appliquer au planeur et au remorqueur. Il est donc prêt pour le cœur
//! multi-corps (6 ddl) et déjà utilisable avec n'importe quelle cinématique.
//!
//! **Tous les paramètres par défaut sont des hypothèses** (rigidité, masse linéique, faible maillon) : aucun relevé
//! d'un vrai remorquage n'existe encore (BIBLE Q4, Q5). Ils servent à tester le solveur, pas à représenter un câble réel.

use fg_base::{DVec3, G};

/// Caractéristiques du câble.
#[derive(Clone, Copy, Debug)]
pub struct CableParams {
    /// Longueur au repos (m).
    pub length: f64,
    /// Rigidité en traction EA (N) : tension = EA · allongement relatif.
    pub ea: f64,
    /// Masse linéique (kg/m).
    pub mass_per_m: f64,
    /// Diamètre (m), pour la traînée.
    pub diameter: f64,
    /// Coefficient de traînée transversale.
    pub cd: f64,
    /// Rapport d'amortissement de chaque segment (0 à 1) : 1 = critique.
    pub damping_ratio: f64,
    /// Tension de rupture du faible maillon (N).
    pub weak_link: f64,
    /// Nombre de segments.
    pub segments: usize,
}

impl Default for CableParams {
    /// Valeurs d'essai : 60 m, EA = 100 kN, 0,08 kg/m, 10 mm, faible maillon à 6 kN. HYPOTHÈSES (voir l'entête).
    fn default() -> Self {
        Self {
            length: 60.0,
            ea: 100_000.0,
            mass_per_m: 0.08,
            diameter: 0.010,
            cd: 1.1,
            damping_ratio: 0.3,
            weak_link: 6_000.0,
            segments: 16,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Node {
    pos: DVec3,
    vel: DVec3,
}

/// Forces du câble sur ses deux extrémités.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CableLoad {
    /// Force exercée par le câble sur le corps de l'extrémité A (N) et sur celui de l'extrémité B.
    pub on_a: DVec3,
    pub on_b: DVec3,
    /// Plus forte tension de segment (N).
    pub max_tension: f64,
}

#[derive(Clone, Debug)]
pub struct Cable {
    p: CableParams,
    nodes: Vec<Node>,
    /// Longueur au repos d'un segment (m), masse d'un nœud (kg), rigidité (N/m) et amortissement (N·s/m) d'un segment.
    seg_len: f64,
    node_mass: f64,
    k: f64,
    c: f64,
    broken: bool,
    released: bool,
}

impl Cable {
    /// Câble tendu en ligne droite entre `a` et `b` (la distance peut différer de la longueur au repos).
    pub fn between(a: DVec3, b: DVec3, p: CableParams) -> Self {
        let n = p.segments.max(2);
        let seg_len = p.length / n as f64;
        let node_mass = p.mass_per_m * seg_len;
        let k = p.ea / seg_len;
        let c = 2.0 * p.damping_ratio * libm::sqrt(k * node_mass);
        let nodes = (0..=n)
            .map(|i| Node {
                pos: a.lerp(b, i as f64 / n as f64),
                vel: DVec3::ZERO,
            })
            .collect();
        Self {
            p,
            nodes,
            seg_len,
            node_mass,
            k,
            c,
            broken: false,
            released: false,
        }
    }

    pub fn params(&self) -> &CableParams {
        &self.p
    }
    pub fn is_broken(&self) -> bool {
        self.broken
    }
    pub fn is_released(&self) -> bool {
        self.released
    }
    /// Le câble transmet-il encore une force ?
    pub fn is_attached(&self) -> bool {
        !self.broken && !self.released
    }
    /// Largage volontaire (poignée) : plus aucune force aux extrémités.
    pub fn release(&mut self) {
        self.released = true;
    }
    pub fn node_positions(&self) -> impl Iterator<Item = DVec3> + '_ {
        self.nodes.iter().map(|n| n.pos)
    }

    /// Pas de temps maximal stable d'un schéma explicite pour ces paramètres (s).
    pub fn max_stable_dt(&self) -> f64 {
        2.0 / libm::sqrt(4.0 * self.k / self.node_mass)
    }

    /// Avance de `dt` secondes. `a` et `b` : (position, vitesse) des extrémités au début du pas, supposées uniformes
    /// pendant le pas. `wind` : vent (m/s) pour la traînée. Renvoie la force moyenne sur le pas.
    pub fn step(
        &mut self,
        dt: f64,
        a: (DVec3, DVec3),
        b: (DVec3, DVec3),
        wind: DVec3,
    ) -> CableLoad {
        // Sous-pas : 40 % du pas stable, pour garder de la marge avec l'amortissement.
        let sub = ((dt / (0.4 * self.max_stable_dt())).ceil() as usize).max(1);
        let h = dt / sub as f64;
        let n = self.nodes.len() - 1;
        let mut acc = CableLoad::default();

        for s in 0..sub {
            let t = (s + 1) as f64 * h;
            self.nodes[0] = Node {
                pos: a.0 + a.1 * t,
                vel: a.1,
            };
            // Câble largué ou rompu : l'extrémité B (côté planeur) devient libre et pend sous l'effet de la pesanteur ;
            // l'extrémité A reste accrochée au remorqueur.
            let free_end = !self.is_attached();
            if !free_end {
                self.nodes[n] = Node {
                    pos: b.0 + b.1 * t,
                    vel: b.1,
                };
            }

            let mut f = vec![DVec3::ZERO; n + 1];
            let mut max_t: f64 = 0.0;
            // Ressorts-amortisseurs unilatéraux.
            for i in 0..n {
                let d = self.nodes[i + 1].pos - self.nodes[i].pos;
                let len = d.length();
                if len < 1e-12 {
                    continue;
                }
                let dir = d / len;
                let stretch = len - self.seg_len;
                if stretch > 0.0 {
                    let rel_v = (self.nodes[i + 1].vel - self.nodes[i].vel).dot(dir);
                    // L'amortissement ne peut pas rendre la tension négative : un câble ne pousse pas.
                    let tension = (self.k * stretch + self.c * rel_v).max(0.0);
                    max_t = max_t.max(tension);
                    f[i] += dir * tension;
                    f[i + 1] -= dir * tension;
                }
            }
            if max_t > self.p.weak_link {
                self.broken = true;
            }
            // Pesanteur et traînée sur les nœuds libres.
            let drag_k = 0.5 * 1.225 * self.p.cd * self.p.diameter * self.seg_len;
            let weight = DVec3::new(0.0, 0.0, -G * self.node_mass);
            let upper = if free_end { n + 1 } else { n };
            for (node, force) in self.nodes[1..upper].iter_mut().zip(&mut f[1..upper]) {
                let rel = node.vel - wind;
                *force += weight - rel * (drag_k * rel.length());
                node.vel += *force / self.node_mass * h;
                node.pos += node.vel * h;
            }
            if self.is_attached() {
                acc.on_a += f[0];
                acc.on_b += f[n];
            }
            acc.max_tension = acc.max_tension.max(max_t);
        }
        acc.on_a /= sub as f64;
        acc.on_b /= sub as f64;
        acc
    }

    /// Tension du segment qui touche l'extrémité A (N), 0 si le câble est mou ou lâché.
    pub fn tension_at_a(&self) -> f64 {
        if !self.is_attached() {
            return 0.0;
        }
        let d = self.nodes[1].pos - self.nodes[0].pos;
        (self.k * (d.length() - self.seg_len)).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixe(p: DVec3) -> (DVec3, DVec3) {
        (p, DVec3::ZERO)
    }

    /// Sans pesanteur : on fait un câble sans masse linéique effective en ignorant G via une masse minuscule.
    fn leger() -> CableParams {
        CableParams {
            mass_per_m: 1e-4,
            ..Default::default()
        }
    }

    fn laisser_se_stabiliser(c: &mut Cable, a: DVec3, b: DVec3, secondes: f64) -> CableLoad {
        let mut last = CableLoad::default();
        let dt = 1.0 / 240.0;
        for _ in 0..(secondes / dt) as usize {
            last = c.step(dt, fixe(a), fixe(b), DVec3::ZERO);
        }
        last
    }

    #[test]
    fn tendu_la_tension_vaut_ea_fois_l_allongement() {
        let p = leger();
        let (a, b) = (DVec3::ZERO, DVec3::new(p.length * 1.03, 0.0, 0.0));
        let mut c = Cable::between(a, b, p);
        let l = laisser_se_stabiliser(&mut c, a, b, 3.0);
        let attendu = p.ea * 0.03; // 3 kN
        assert!(
            (l.on_a.x - attendu).abs() / attendu < 0.02,
            "sur A : {} N, attendu {attendu}",
            l.on_a.x
        );
        assert!(
            (l.on_b.x + attendu).abs() / attendu < 0.02,
            "sur B : {} N",
            l.on_b.x
        );
        // Action et réaction : les deux forces s'opposent.
        assert!((l.on_a + l.on_b).length() < 0.02 * attendu);
    }

    #[test]
    fn mou_ne_pousse_pas() {
        let p = leger();
        let (a, b) = (DVec3::ZERO, DVec3::new(p.length * 0.9, 0.0, 0.0));
        let mut c = Cable::between(a, b, p);
        let l = laisser_se_stabiliser(&mut c, a, b, 2.0);
        assert!(l.on_a.length() < 1.0 && l.on_b.length() < 1.0, "{l:?}");
        assert!(c.tension_at_a() < 1.0);
    }

    #[test]
    fn fleche_d_un_cable_horizontal_suit_la_parabole() {
        // Câble de 60 m de portée, 1,2 m de plus que la portée : flèche ≈ √(3 D ΔL / 8) = 5,2 m (parabole, petites flèches),
        // tension horizontale H = w D² / (8 f), w = ρ g.
        let p = CableParams {
            length: 61.2,
            ..Default::default()
        };
        let (a, b) = (DVec3::new(0.0, 0.0, 100.0), DVec3::new(60.0, 0.0, 100.0));
        let mut c = Cable::between(a, b, p);
        // On le fait chuter d'abord en l'amortissant fortement (air visqueux simulé par un vent contraire nul + durée longue).
        let l = laisser_se_stabiliser(&mut c, a, b, 120.0);
        let fleche_mesuree = 100.0 - c.node_positions().map(|n| n.z).fold(f64::MAX, f64::min);
        let fleche = (3.0 * 60.0 * 1.2 / 8.0f64).sqrt();
        assert!(
            (fleche_mesuree - fleche).abs() / fleche < 0.12,
            "flèche {fleche_mesuree} m, parabole {fleche} m"
        );
        let w = p.mass_per_m * G;
        let h = w * 60.0 * 60.0 / (8.0 * fleche);
        let attendu = (h * h + (w * 30.0).powi(2)).sqrt();
        assert!(
            (l.on_a.length() - attendu).abs() / attendu < 0.15,
            "tension {} N, attendue {attendu} N",
            l.on_a.length()
        );
    }

    #[test]
    fn le_faible_maillon_casse_et_le_cable_ne_transmet_plus_rien() {
        let p = leger(); // faible maillon à 6 kN : 6 % d'allongement
        let (a, b) = (DVec3::ZERO, DVec3::new(p.length * 1.10, 0.0, 0.0));
        let mut c = Cable::between(a, b, p);
        let l = c.step(1.0 / 240.0, fixe(a), fixe(b), DVec3::ZERO);
        assert!(
            c.is_broken(),
            "10 % d'allongement = 10 kN > 6 kN, max {}",
            l.max_tension
        );
        let apres = c.step(1.0 / 240.0, fixe(a), fixe(b), DVec3::ZERO);
        assert_eq!(apres.on_a, DVec3::ZERO);
        assert_eq!(c.tension_at_a(), 0.0);
    }

    #[test]
    fn largage_volontaire() {
        let p = leger();
        let (a, b) = (DVec3::ZERO, DVec3::new(p.length * 1.02, 0.0, 0.0));
        let mut c = Cable::between(a, b, p);
        let avant = laisser_se_stabiliser(&mut c, a, b, 1.0);
        assert!(avant.on_a.length() > 1_000.0);
        c.release();
        assert!(c.is_released() && !c.is_broken());
        let apres = c.step(1.0 / 240.0, fixe(a), fixe(b), DVec3::ZERO);
        assert_eq!(apres.on_a, DVec3::ZERO);
    }

    #[test]
    fn le_pas_demande_est_stable() {
        let c = Cable::between(
            DVec3::ZERO,
            DVec3::new(60.0, 0.0, 0.0),
            CableParams::default(),
        );
        assert!(c.max_stable_dt() > 1e-3, "{}", c.max_stable_dt());
        // À 240 Hz le solveur fait des sous-pas, et ne diverge pas même avec des extrémités qui bougent vite.
        let mut c = Cable::between(
            DVec3::ZERO,
            DVec3::new(60.0, 0.0, 0.0),
            CableParams::default(),
        );
        let (mut a, mut b) = (DVec3::ZERO, DVec3::new(61.0, 0.0, 0.0));
        let v = DVec3::new(33.0, 0.0, 2.0); // remorquage à 120 km/h, en montée
        for _ in 0..(20 * 240) {
            let l = c.step(1.0 / 240.0, (a, v), (b, v), DVec3::ZERO);
            assert!(
                l.on_a.is_finite() && l.on_a.length() < 1e6,
                "divergence : {l:?}"
            );
            a += v / 240.0;
            b += v / 240.0;
        }
    }

    #[test]
    fn apres_le_largage_le_bout_libre_pend_et_le_cote_remorqueur_reste_accroche() {
        let p = CableParams::default();
        let (a, b) = (
            DVec3::new(0.0, 0.0, 500.0),
            DVec3::new(p.length * 1.02, 0.0, 500.0),
        );
        let mut c = Cable::between(a, b, p);
        laisser_se_stabiliser(&mut c, a, b, 1.0);
        c.release();
        // Le remorqueur ne bouge pas ; le planeur s'éloigne : le câble ne doit pas le suivre.
        let loin = DVec3::new(500.0, 0.0, 500.0);
        for _ in 0..(10.0 * 240.0) as usize {
            c.step(1.0 / 240.0, fixe(a), fixe(loin), DVec3::ZERO);
        }
        let nodes: Vec<DVec3> = c.node_positions().collect();
        assert!((nodes[0] - a).length() < 1e-9, "côté remorqueur accroché");
        let bout = *nodes.last().unwrap();
        assert!(bout.z < 500.0 - 20.0, "le bout libre pend : z = {}", bout.z);
        assert!(
            bout.x < 120.0,
            "le bout libre ne suit pas le planeur : x = {}",
            bout.x
        );
        assert!(nodes.iter().all(|n| n.is_finite()));
    }

    #[test]
    fn determinisme() {
        let run = || {
            let mut c = Cable::between(
                DVec3::ZERO,
                DVec3::new(61.0, 0.0, 0.0),
                CableParams::default(),
            );
            let mut l = CableLoad::default();
            for i in 0..2400 {
                let b = DVec3::new(61.0 + 0.5 * libm::sin(i as f64 * 0.01), 0.0, 0.0);
                l = c.step(
                    1.0 / 240.0,
                    (DVec3::ZERO, DVec3::ZERO),
                    (b, DVec3::ZERO),
                    DVec3::ZERO,
                );
            }
            (l.on_a.x.to_bits(), l.on_b.x.to_bits())
        };
        assert_eq!(run(), run());
    }
}
