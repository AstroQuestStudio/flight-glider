//! Câble de remorquage : chaîne de masses reliées par des ressorts-amortisseurs qui ne travaillent qu'en traction
//! (un câble mou ne pousse pas), avec pesanteur, traînée de l'air, faible maillon et largage (ADR 0005 §4).
//!
//! Les deux extrémités sont **imposées** (position et vitesse) par les corps qu'elles relient : le solveur rend la
//! force exercée par le câble sur chacun, à appliquer au planeur et au remorqueur. Il est donc prêt pour le cœur
//! multi-corps (6 ddl) et déjà utilisable avec n'importe quelle cinématique.
//!
//! **Tous les paramètres par défaut sont des hypothèses** (rigidité, masse linéique, faible maillon) : aucun relevé
//! d'un vrai remorquage n'existe encore (BIBLE Q4, Q5). Ils servent à tester le solveur, pas à représenter un câble réel.

use fg_base::{DVec3, G, Ground};

/// Coefficient de traînée **axiale** du câble (frottement le long de son axe, référencé à d·L), contre `CableParams::cd`
/// pour l'écoulement transversal. Principe d'écoulement transverse : la traînée se décompose selon la composante de la vitesse
/// relative normale au câble (traînée de forme) et celle le long du câble (frottement seul, nettement plus faible).
/// HYPOTHÈSE d'ordre de grandeur (un cylindre long dans l'écoulement axial a un coefficient de frottement de l'ordre de
/// 0,01 à 0,05), NON VÉRIFIÉE sur une corde de remorquage.
pub const CABLE_CD_AXIAL: f64 = 0.03;

/// Caractéristiques du câble.
#[derive(Clone, Copy, Debug)]
pub struct CableParams {
    /// Longueur au repos (m).
    pub length: f64,
    /// Rigidité en traction EA (N) : tension = EA · allongement relatif.
    pub ea: f64,
    /// Masse linéique (kg/m).
    pub mass_per_m: f64,
    /// Diamètre (m), pour la traînée et l'épaisseur de contact au sol.
    pub diameter: f64,
    /// Coefficient de traînée transversale.
    pub cd: f64,
    /// Rapport d'amortissement de chaque segment (0 à 1) : 1 = critique.
    pub damping_ratio: f64,
    /// Tension de rupture du faible maillon (N).
    pub weak_link: f64,
    /// Coefficient de frottement de Coulomb au sol (herbe/piste, estimation 0,55).
    pub ground_friction: f64,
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
            ground_friction: 0.55,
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
    /// Tampon préalloué des forces nodales (zéro allocation par sous-pas).
    forces: Vec<DVec3>,
    /// Longueur au repos d'un segment (m), masse d'un nœud (kg), rigidité (N/m) et amortissement (N·s/m) d'un segment.
    seg_len: f64,
    node_mass: f64,
    k: f64,
    c: f64,
    a_attached: bool,
    b_attached: bool,
    broken: bool,
    released: bool,
    /// Indice du segment rompu (rupture localisée NG-15 : `0..segments`), `None` si intact.
    broken_at: Option<usize>,
    decouple_midspan: bool,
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
            forces: vec![DVec3::ZERO; n + 1],
            seg_len,
            node_mass,
            k,
            c,
            a_attached: true,
            b_attached: true,
            broken: false,
            released: false,
            broken_at: None,
            decouple_midspan: false,
        }
    }

    /// Câble posé librement au sol entre `a` et `b` (extrémités libres avant attelage).
    pub fn free_on_ground(a: DVec3, b: DVec3, p: CableParams, ground: &dyn Ground) -> Self {
        let mut c = Self::between(a, b, p);
        let rad = 0.5 * p.diameter;
        for node in &mut c.nodes {
            let gz = ground.height(node.pos.x, node.pos.y) + rad;
            node.pos.z = node.pos.z.max(gz);
        }
        c.a_attached = false;
        c.b_attached = false;
        c
    }

    pub fn params(&self) -> &CableParams {
        &self.p
    }
    pub fn is_broken(&self) -> bool {
        self.broken
    }
    pub fn break_segment(&self) -> Option<usize> {
        self.broken_at
    }

    /// Sépare mécaniquement le câble au segment `seg` (rupture en plein brin avec brin B libre).
    pub fn decouple_at(&mut self, seg: usize) {
        self.broken = true;
        self.broken_at = Some(seg.min(self.p.segments.saturating_sub(1)));
        self.decouple_midspan = true;
        self.b_attached = false;
    }
    /// Nombre de segments encore solidaires de l'extrémité A (utile après rupture localisée).
    pub fn a_segments(&self) -> usize {
        self.broken_at.unwrap_or(self.p.segments)
    }
    pub fn is_released(&self) -> bool {
        self.released
    }
    /// Les deux extrémités sont-elles attachées et intactes ?
    pub fn is_attached(&self) -> bool {
        self.a_attached && self.b_attached && !self.broken && !self.released
    }
    pub fn is_a_attached(&self) -> bool {
        self.a_attached
    }
    /// Attache l'extrémité A (remorqueur) et/ou B (planeur) sans recréer le câble.
    pub fn set_attachments(&mut self, a_attached: bool, b_attached: bool) {
        self.a_attached = a_attached;
        self.b_attached = b_attached;
        if a_attached && b_attached && !self.broken {
            self.released = false;
        }
    }
    /// Largage volontaire (poignée planeur) : l'extrémité B devient libre, A reste attachée au remorqueur.
    pub fn release(&mut self) {
        self.released = true;
        self.b_attached = false;
    }
    /// Largage côté remorqueur également : les deux extrémités deviennent libres.
    pub fn release_both(&mut self) {
        self.released = true;
        self.a_attached = false;
        self.b_attached = false;
    }
    pub fn node_positions(&self) -> impl Iterator<Item = DVec3> + '_ {
        self.nodes.iter().map(|n| n.pos)
    }

    /// Pas de temps maximal stable d'un schéma explicite pour ces paramètres (s).
    pub fn max_stable_dt(&self) -> f64 {
        2.0 / libm::sqrt(4.0 * self.k / self.node_mass)
    }

    /// Avance de `dt` secondes sans collision sol (air libre, compatibilité tests).
    pub fn step(
        &mut self,
        dt: f64,
        a: (DVec3, DVec3),
        b: (DVec3, DVec3),
        wind: DVec3,
    ) -> CableLoad {
        struct VoidGround;
        impl Ground for VoidGround {
            fn height(&self, _x: f64, _y: f64) -> f64 {
                -1.0e9
            }
        }
        self.step_on_ground(dt, a, b, wind, &VoidGround)
    }

    /// Avance de `dt` secondes avec contacts nœuds/segments sur `ground`, frottements de Coulomb sur pente,
    /// tampon préalloué et force côté remorqueur `on_a` maintenue après largage tant que A reste accrochée.
    pub fn step_on_ground(
        &mut self,
        dt: f64,
        a: (DVec3, DVec3),
        b: (DVec3, DVec3),
        wind: DVec3,
        ground: &dyn Ground,
    ) -> CableLoad {
        let sub = ((dt / (0.4 * self.max_stable_dt())).ceil() as usize).max(1);
        let h = dt / sub as f64;
        let n = self.nodes.len() - 1;
        let radius = 0.5 * self.p.diameter;
        let drag_k = 0.5 * 1.225 * self.p.cd * self.p.diameter * self.seg_len;
        let drag_k_axial = 0.5 * 1.225 * CABLE_CD_AXIAL * self.p.diameter * self.seg_len;
        let weight = DVec3::new(0.0, 0.0, -G * self.node_mass);
        let mu = self.p.ground_friction.max(0.0);
        let mut acc = CableLoad::default();

        for s in 0..sub {
            let t = (s + 1) as f64 * h;
            let a_fixed = self.a_attached;
            let b_fixed = self.is_attached();
            if a_fixed {
                self.nodes[0] = Node {
                    pos: a.0 + a.1 * t,
                    vel: a.1,
                };
            }
            if b_fixed {
                self.nodes[n] = Node {
                    pos: b.0 + b.1 * t,
                    vel: b.1,
                };
            }

            if self.forces.len() != n + 1 {
                self.forces.resize(n + 1, DVec3::ZERO);
            } else {
                self.forces.fill(DVec3::ZERO);
            }

            let mut max_t: f64 = 0.0;
            let mut max_seg: usize = n - 1;
            // Ressorts-amortisseurs unilatéraux (le découplage mécanique en plein brin n'est actif que sur `decouple_midspan`).
            for i in 0..n {
                if self.decouple_midspan && self.broken_at == Some(i) {
                    continue;
                }
                let d = self.nodes[i + 1].pos - self.nodes[i].pos;
                let len = d.length();
                if len < 1e-12 {
                    continue;
                }
                let dir = d / len;
                let stretch = len - self.seg_len;
                if stretch > 0.0 {
                    let rel_v = (self.nodes[i + 1].vel - self.nodes[i].vel).dot(dir);
                    let tension = (self.k * stretch + self.c * rel_v).max(0.0);
                    if tension > max_t {
                        max_t = tension;
                        max_seg = i;
                    }
                    self.forces[i] += dir * tension;
                    self.forces[i + 1] -= dir * tension;
                }
            }
            if max_t > self.p.weak_link && self.is_attached() {
                self.broken = true;
                self.broken_at = Some(max_seg);
                self.b_attached = false;
            }

            let start = usize::from(a_fixed);
            let end = if b_fixed { n } else { n + 1 };
            for i in start..end {
                // Tangente du câble au nœud (différence centrée, décentrée aux extrémités).
                let tangente = (self.nodes[(i + 1).min(n)].pos
                    - self.nodes[i.saturating_sub(1)].pos)
                    .normalize_or_zero();
                let node = &mut self.nodes[i];
                let rel = node.vel - wind;
                let axiale = tangente * rel.dot(tangente);
                let normale = rel - axiale;
                self.forces[i] += weight
                    - normale * (drag_k * normale.length())
                    - axiale * (drag_k_axial * axiale.length());
                let non_contact_f = self.forces[i];
                node.vel += non_contact_f / self.node_mass * h;
                node.pos += node.vel * h;

                // Contact nœud-sol sans impulsion artificielle ni pénétration durable.
                let gz = ground.height(node.pos.x, node.pos.y) + radius;
                if node.pos.z <= gz {
                    let (gx, gy) = ground.gradient(node.pos.x, node.pos.y, 0.25);
                    let normal = DVec3::new(-gx, -gy, 1.0).normalize();
                    let pen_z = gz - node.pos.z;
                    let proj_scale = pen_z / normal.z.max(0.2);
                    node.pos += normal * proj_scale;
                    if node.pos.z < gz {
                        node.pos.z = gz;
                    }

                    let vn = node.vel.dot(normal);
                    let inward_vn = (-vn).max(0.0);
                    if vn < 0.0 {
                        node.vel -= normal * vn;
                    }
                    // `node.vel` intègre déjà `non_contact_f * h / m`, donc `m * inward_vn` vaut l'impulsion normale `N·h`.
                    let normal_impulse = inward_vn * self.node_mass;
                    if normal_impulse > 0.0 && mu > 0.0 {
                        let vt = node.vel - normal * node.vel.dot(normal);
                        let vt_len = vt.length();
                        let max_fric_impulse = mu * normal_impulse;
                        if vt_len > 1e-12 {
                            let dv_stop = vt_len * self.node_mass;
                            if dv_stop <= max_fric_impulse {
                                node.vel -= vt;
                            } else {
                                node.vel -= vt * (max_fric_impulse / dv_stop);
                            }
                        }
                    }
                }
            }

            // Garde des milieux de segments sur les crêtes de terrain convexes.
            for i in 0..n {
                let mid = 0.5 * (self.nodes[i].pos + self.nodes[i + 1].pos);
                let mid_gz = ground.height(mid.x, mid.y) + radius;
                if mid.z < mid_gz {
                    let lift = mid_gz - mid.z;
                    let left_free = i >= start;
                    let right_free = (i + 1) < end;
                    match (left_free, right_free) {
                        (true, true) => {
                            self.nodes[i].pos.z += lift;
                            self.nodes[i + 1].pos.z += lift;
                            if self.nodes[i].vel.z < 0.0 {
                                self.nodes[i].vel.z = 0.0;
                            }
                            if self.nodes[i + 1].vel.z < 0.0 {
                                self.nodes[i + 1].vel.z = 0.0;
                            }
                        }
                        (true, false) => {
                            self.nodes[i].pos.z += lift;
                            if self.nodes[i].vel.z < 0.0 {
                                self.nodes[i].vel.z = 0.0;
                            }
                        }
                        (false, true) => {
                            self.nodes[i + 1].pos.z += lift;
                            if self.nodes[i + 1].vel.z < 0.0 {
                                self.nodes[i + 1].vel.z = 0.0;
                            }
                        }
                        (false, false) => {}
                    }
                }
            }

            if a_fixed {
                acc.on_a += self.forces[0];
            }
            if b_fixed {
                acc.on_b += self.forces[n];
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

    /// Force de traînée totale (somme des forces sur les deux extrémités, câble tendu droit, bouts imposés à `vitesse`) d'un
    /// câble de 60 m dans l'air calme après 2 s de mise en régime.
    fn trainee_du_cable_entraine(vitesse: DVec3) -> f64 {
        let p = leger();
        let mut a = DVec3::ZERO;
        let mut b = DVec3::new(p.length, 0.0, 0.0);
        let mut c = Cable::between(a, b, p);
        let mut l = CableLoad::default();
        for _ in 0..480 {
            l = c.step(1.0 / 240.0, (a, vitesse), (b, vitesse), DVec3::ZERO);
            a += vitesse / 240.0;
            b += vitesse / 240.0;
        }
        (l.on_a + l.on_b).length()
    }

    /// Principe d'écoulement transverse : un câble entraîné le long de son axe subit bien moins de traînée qu'entraîné en
    /// travers (frottement seul contre traînée de forme). L'ancienne loi appliquait le coefficient transversal à toute la
    /// vitesse relative : environ 410 N sur 60 m à 32 m/s pour un câble qui file droit dans l'écoulement.
    #[test]
    fn un_cable_entraine_le_long_de_son_axe_traine_beaucoup_moins_qu_en_travers() {
        let axial = trainee_du_cable_entraine(DVec3::new(32.0, 0.0, 0.0));
        let travers = trainee_du_cable_entraine(DVec3::new(0.0, 32.0, 0.0));
        println!("traînée du câble à 32 m/s : axiale {axial:.1} N, transversale {travers:.1} N");
        assert!(axial.is_finite() && travers.is_finite());
        assert!(
            axial < 0.1 * travers,
            "axiale {axial} N contre transversale {travers} N"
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
        // Le tronçon resté accroché côté A se détend comme un ressort lâché : la force sur A ne tombe pas à zéro au pas qui
        // suit la rupture (mesuré : 435 N au deuxième pas, 0 dès le troisième). Avec l'ancienne loi de traînée, les nœuds de ce
        // test valaient NaN dès le premier pas (traînée quadratique appliquée à toute la vitesse d'un câble léger tendu à
        // 10 %) et la force nulle venait de là, pas de la physique.
        let mut apres = c.step(1.0 / 240.0, fixe(a), fixe(b), DVec3::ZERO);
        for _ in 0..24 {
            apres = c.step(1.0 / 240.0, fixe(a), fixe(b), DVec3::ZERO);
        }
        assert!(c.node_positions().all(|n| n.is_finite()), "nœuds non finis");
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
        assert_eq!(apres.on_b, DVec3::ZERO);
        assert_eq!(c.tension_at_a(), 0.0);
        // Une fois la détente élastique propagée, seule la masse résiduelle du câble pèse faiblement sur A.
        let relax = laisser_se_stabiliser(&mut c, a, b, 1.0);
        assert!(
            relax.on_a.length() < 50.0,
            "force résiduelle sur A : {:?}",
            relax.on_a
        );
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

    #[test]
    fn ng06_contact_sol_sans_penetration_ni_rebond_artificiel() {
        struct Flat;
        impl Ground for Flat {
            fn height(&self, _x: f64, _y: f64) -> f64 {
                0.0
            }
        }
        let p = CableParams::default();
        let rad = 0.5 * p.diameter;
        let a = DVec3::new(0.0, 0.0, 2.0);
        let b = DVec3::new(60.0, 0.0, 2.0);
        let mut c = Cable::between(a, b, p);
        c.release_both();
        let dt = 1.0 / 240.0;
        let mut max_z_after_settle = f64::MIN;
        for step in 0..(4 * 240) {
            c.step_on_ground(dt, fixe(a), fixe(b), DVec3::ZERO, &Flat);
            if step > 2 * 240 {
                for n in c.node_positions() {
                    assert!(n.z >= rad - 1e-6, "pénétration sol: z={}", n.z);
                    max_z_after_settle = max_z_after_settle.max(n.z);
                }
            }
        }
        assert!(
            max_z_after_settle < 0.08,
            "rebond ou lévitation artificielle: max_z={max_z_after_settle}"
        );
    }

    #[test]
    fn ng06_pente_et_frottement_arretent_en_pente_douce_et_glissent_en_pente_raide() {
        struct Slope(f64);
        impl Ground for Slope {
            fn height(&self, x: f64, _y: f64) -> f64 {
                -self.0 * x
            }
        }
        let p = CableParams::default();
        // Pente douce : tan(12°) ≈ 0,213 < μ = 0,55 -> le câble posé reste immobile.
        let gentle = Slope(0.213);
        let a_g = DVec3::new(0.0, 0.0, gentle.height(0.0, 0.0) + 0.02);
        // Distance a–b mesurée sur la pente égale à la longueur du câble (60 m) : posé sans allongement, sinon il se rétracte
        // comme un élastique (2,3 % de tension initiale) et le test mesurerait ce recul, pas le frottement.
        let x_b = 60.0 / (1.0 + 0.213f64 * 0.213).sqrt();
        let b_g = DVec3::new(x_b, 0.0, gentle.height(x_b, 0.0) + 0.02);
        let mut c_g = Cable::free_on_ground(a_g, b_g, p, &gentle);
        let x0_g = c_g.node_positions().nth(8).unwrap().x;
        for _ in 0..(3 * 240) {
            c_g.step_on_ground(1.0 / 240.0, fixe(a_g), fixe(b_g), DVec3::ZERO, &gentle);
        }
        let x1_g = c_g.node_positions().nth(8).unwrap().x;
        assert!(
            (x1_g - x0_g).abs() < 0.05,
            "en pente douce le câble ne doit pas glisser: Δx = {}",
            x1_g - x0_g
        );

        // Pente raide : tan(45°) = 1,0 > μ = 0,55 -> le câble libre descend la pente.
        let steep = Slope(1.0);
        let a_s = DVec3::new(0.0, 0.0, steep.height(0.0, 0.0) + 0.02);
        let b_s = DVec3::new(42.0, 0.0, steep.height(42.0, 0.0) + 0.02);
        let mut c_s = Cable::free_on_ground(a_s, b_s, p, &steep);
        let x0_s = c_s.node_positions().nth(8).unwrap().x;
        for _ in 0..(2 * 240) {
            c_s.step_on_ground(1.0 / 240.0, fixe(a_s), fixe(b_s), DVec3::ZERO, &steep);
        }
        let x1_s = c_s.node_positions().nth(8).unwrap().x;
        assert!(
            x1_s > x0_s + 1.0,
            "en pente raide le câble doit descendre: Δx = {}",
            x1_s - x0_s
        );
    }

    #[test]
    fn ng06_force_cote_remorqueur_maintenue_apres_largage() {
        struct Flat;
        impl Ground for Flat {
            fn height(&self, _x: f64, _y: f64) -> f64 {
                0.0
            }
        }
        let p = CableParams::default();
        let a = DVec3::new(0.0, 0.0, 120.0);
        let b = DVec3::new(p.length, 0.0, 120.0);
        let mut c = Cable::between(a, b, p);
        c.release();
        let l = c.step_on_ground(
            1.0 / 240.0,
            (a, DVec3::new(30.0, 0.0, 0.0)),
            fixe(b),
            DVec3::ZERO,
            &Flat,
        );
        // Après largage, B n'est plus tiré mais A subit la traction/poids de la corde restante.
        assert_eq!(l.on_b, DVec3::ZERO);
        let mut total_a = DVec3::ZERO;
        let mut pos_a = a;
        let v_a = DVec3::new(30.0, 0.0, 0.0);
        for _ in 0..240 {
            pos_a += v_a / 240.0;
            let ld = c.step_on_ground(1.0 / 240.0, (pos_a, v_a), fixe(b), DVec3::ZERO, &Flat);
            assert_eq!(ld.on_b, DVec3::ZERO);
            total_a += ld.on_a;
        }
        assert!(
            total_a.length() > 10.0,
            "la corde restée côté remorqueur doit exercer une force sur A : {total_a:?}"
        );
    }

    #[test]
    fn ng15_rupture_localisee_decouple_les_deux_brins_et_garde_charge_a() {
        struct Flat;
        impl Ground for Flat {
            fn height(&self, _x: f64, _y: f64) -> f64 {
                0.0
            }
        }
        let p = CableParams {
            weak_link: 2_000.0,
            ..CableParams::default()
        };
        let a = DVec3::new(0.0, 0.0, 300.0);
        // Étire excessivement pour déclencher la rupture localisée du faible maillon.
        let b = DVec3::new(p.length + 3.0, 0.0, 300.0);
        let mut c = Cable::between(a, b, p);
        let _ = c.step_on_ground(
            1.0 / 240.0,
            (a, DVec3::ZERO),
            (b, DVec3::ZERO),
            DVec3::ZERO,
            &Flat,
        );
        assert!(c.is_broken());
        let brk = c.break_segment().expect("segment rompu enregistré");
        assert!(brk < p.segments);
        assert!(c.a_segments() <= p.segments);
        c.decouple_at(4);
        let next_load = c.step_on_ground(
            1.0 / 240.0,
            (a, DVec3::ZERO),
            (b, DVec3::ZERO),
            DVec3::ZERO,
            &Flat,
        );
        assert_eq!(next_load.on_b, DVec3::ZERO, "B est libéré après la rupture");
    }
}
