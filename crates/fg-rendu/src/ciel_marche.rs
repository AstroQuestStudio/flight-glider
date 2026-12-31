//! La marche des rayons de `ciel_nuages.wesl` refaite sur le processeur, avec une vraie météo de `fg-atmo`, pour deux
//! choses qu'on ne peut pas observer sur la carte graphique d'ici : compter les lectures de textures, et vérifier que les
//! raccourcis de la grille (plancher, plafond, voiles) ne changent **aucun bit** du résultat. À tenir à jour avec le
//! shader : ce n'est pas lui qui s'exécute, et le filtrage du processeur n'est pas celui d'une carte.

use fg_sim::fg_atmo::{Atmosphere, Conditions};

use super::*;

const SIGMA: f32 = 0.045;

#[derive(Default, Clone, Copy)]
struct Compte {
    /// Lectures filtrées (carte météo, bruit 3D) : les coûteuses.
    filtrees: u64,
    /// Lectures d'une case de la grille, sans filtrage.
    cases: u64,
}

struct Monde {
    carte: Carte,
    bruit: Vec<u8>,
    soleil: Vec3,
    cisaillement: Vec2,
    pas: u32,
    pas_soleil: u32,
    /// Avec les raccourcis de la grille, ou la marche de référence.
    raccourcis: bool,
}

fn lisse01(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn melange(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn texel(d: &[u8], o: usize) -> Vec4 {
    Vec4::new(
        f32::from(d[o]),
        f32::from(d[o + 1]),
        f32::from(d[o + 2]),
        f32::from(d[o + 3]),
    ) / 255.0
}

/// Lecture bilinéaire répétée d'une carte de [`CARTE`] texels de côté.
fn carte_en(d: &[u8], q: Vec3) -> Vec4 {
    let p = (q.xz() * (1.0 / COTE_M) as f32 + 0.5) * CARTE as f32 - 0.5;
    let (i, f) = (p.floor(), p - p.floor());
    let n = CARTE as i32;
    let lire = |dx: i32, dy: i32| {
        let x = (i.x as i32 + dx).rem_euclid(n);
        let y = (i.y as i32 + dy).rem_euclid(n);
        texel(d, (y * n + x) as usize * 4)
    };
    lire(0, 0)
        .lerp(lire(1, 0), f.x)
        .lerp(lire(0, 1).lerp(lire(1, 1), f.x), f.y)
}

impl Monde {
    /// Bruit 3D, trilinéaire entre niveaux.
    fn bruit_en(&self, p: Vec3, lod: f32, c: &mut Compte) -> Vec4 {
        c.filtrees += 1;
        let lod = lod.clamp(0.0, (NIVEAUX - 1) as f32);
        let niveau = |n: u32| {
            let cote = (BRUIT >> n) as i32;
            let debut: usize = (0..n).map(|k| (BRUIT >> k).pow(3) * 4).sum();
            let q = p * cote as f32 - 0.5;
            let (i, f) = (q.floor(), q - q.floor());
            let lire = |dx: i32, dy: i32, dz: i32| {
                let x = (i.x as i32 + dx).rem_euclid(cote);
                let y = (i.y as i32 + dy).rem_euclid(cote);
                let z = (i.z as i32 + dz).rem_euclid(cote);
                texel(
                    &self.bruit,
                    debut + ((z * cote + y) * cote + x) as usize * 4,
                )
            };
            let plan = |dz| {
                lire(0, 0, dz)
                    .lerp(lire(1, 0, dz), f.x)
                    .lerp(lire(0, 1, dz).lerp(lire(1, 1, dz), f.x), f.y)
            };
            plan(0).lerp(plan(1), f.z)
        };
        let bas = lod.floor() as u32;
        let haut = (bas + 1).min(NIVEAUX - 1);
        niveau(bas).lerp(niveau(haut), lod - bas as f32)
    }

    /// (couverture, base, sommet, vie)
    fn colonne(&self, q: Vec3, c: &mut Compte) -> (f32, f32, f32, f32) {
        c.filtrees += 1;
        let m = carte_en(&self.carte.a, q);
        (
            m.x,
            m.y * ALT_BASE_MAX as f32,
            m.z * ALT_SOMMET_MAX as f32,
            m.w,
        )
    }

    fn densite(&self, q0: Vec3, detail: bool, lod: f32, c: &mut Compte) -> f32 {
        let base0 = self.colonne(q0, c).1;
        let h0 = (q0.y - base0).max(0.0);
        let q = Vec3::new(
            q0.x - self.cisaillement.x * h0,
            q0.y,
            q0.z - self.cisaillement.y * h0,
        );
        let (couverture, base, sommet, vie) = self.colonne(q, c);
        if couverture <= 0.002 || sommet <= base + 1.0 {
            return 0.0;
        }
        let h = (q.y - base) / (sommet - base);
        if h <= 0.0 || h >= 1.0 {
            return 0.0;
        }
        let profil = lisse01(0.0, 0.05, h) * (1.0 - lisse01(0.75, 1.0, h));
        let mut forme = couverture * profil - 0.18 * h * h;
        let tour = lisse01(1200.0, 4000.0, sommet - base);
        if tour > 0.0 {
            let g = self.bruit_en(q * (1.0 / 3900.0), lod, c);
            forme +=
                (g.x - 0.64) * 1.5 * tour * lisse01(0.0, 0.15, h) * (1.0 - lisse01(0.9, 1.0, h));
        }
        if forme <= 0.0 {
            return 0.0;
        }
        let n = self.bruit_en(q * (1.0 / 1000.0), lod, c);
        let relief = melange(0.35, 1.5, lisse01(0.02, 0.3, h));
        let mut d = ((forme * 1.15 + (n.x - 0.62) * relief - 0.34) * 2.6).clamp(0.0, 1.0);
        if d <= 0.0 {
            return 0.0;
        }
        if detail && d < 1.0 {
            let f = self.bruit_en(q * (1.0 / 260.0), lod, c);
            let fin = f.y * 0.625 + f.z * 0.25 + f.w * 0.125;
            let ronge = melange(fin, 1.0 - fin, (h * 4.0).clamp(0.0, 1.0))
                * (0.35 + 0.45 * (1.0 - vie))
                * melange(0.45, 1.0, lisse01(0.02, 0.25, h));
            d = ((d - ronge) / (1.0 - ronge).max(0.05)).clamp(0.0, 1.0);
        }
        d * lisse01(0.0, 0.35, h + 0.3) * (0.35 + 0.65 * vie)
    }

    fn voiles(&self, q: Vec3, c: &mut Compte) -> Vec2 {
        c.filtrees += 1;
        let b = carte_en(&self.carte.b, q);
        let mut pluie = 0.0;
        if b.x > 0.01 && q.y < self.colonne(q, c).1 {
            let p = Vec3::new(q.x / 700.0, q.y / 4000.0, q.z / 700.0);
            let strie = self.bruit_en(p, 0.0, c).y;
            pluie = b.x * strie * strie * 0.035;
        }
        let mut enclume = 0.0;
        if b.y > 0.01 {
            let e = 1.0 - ((q.y - b.z * ALT_SOMMET_MAX as f32).abs() / 600.0).clamp(0.0, 1.0);
            if e > 0.0 {
                let p = Vec3::new(q.x / 5200.0, q.y / 900.0, q.z / 1400.0);
                let fibre = self.bruit_en(p, 1.0, c).x;
                enclume = b.y * e * lisse01(0.35, 0.8, fibre) * 0.12;
            }
        }
        Vec2::new(pluie, enclume)
    }

    /// La case de la grille sous le rayon à la distance `t` : (occupée, plancher, plafond, voiles).
    fn case_a(&self, o: Vec3, dir: Vec3, t: f32, c: &mut Compte) -> (bool, f32, f32, bool) {
        c.cases += 1;
        let echelle = (1.0 / COTE_M) as f32 * GRILLE as f32;
        let u = (o.xz() * echelle + 0.5 * GRILLE as f32 + dir.xz() * echelle * t).floor();
        let n = GRILLE as i32;
        let (x, y) = ((u.x as i32).rem_euclid(n), (u.y as i32).rem_euclid(n));
        let k = texel(&self.carte.grille, (y * n + x) as usize * 4);
        (
            k.x > 0.0,
            k.y * ALT_SOMMET_MAX as f32,
            k.z * ALT_SOMMET_MAX as f32,
            k.w > 0.0,
        )
    }

    fn vers_soleil(&self, q: Vec3, lod: f32, c: &mut Compte) -> f32 {
        let mut tau = 0.0;
        let mut avant = 0.0;
        let mut pas = 35.0;
        for i in 0..self.pas_soleil {
            let t = avant + pas * 0.5;
            let r = q + self.soleil * t;
            tau += self.densite(r, i < 2, lod + i as f32 * 0.5, c) * pas;
            avant += pas;
            pas *= 1.9;
        }
        tau * SIGMA
    }

    fn lumiere(&self, q: Vec3, d: f32, cos_t: f32, lod: f32, c: &mut Compte) -> Vec3 {
        let hg = |cos: f32, g: f32| {
            let g2 = g * g;
            (1.0 - g2) / (1.0 + g2 - 2.0 * g * cos).max(1e-3).powf(1.5)
        };
        let tau = self.vers_soleil(q, lod, c);
        let (mut l, mut a, mut b, mut k) = (0.0, 1.0, 1.0, 1.0);
        for _ in 0..3 {
            let phase = melange(hg(cos_t, 0.65 * k), hg(cos_t, -0.2 * k), 0.4);
            l += a * (-tau * b).exp() * phase;
            a *= 0.45;
            b *= 0.35;
            k *= 0.45;
        }
        let poudre = 1.0 - 0.45 * (-d * 6.0).exp();
        let (_, base, sommet, _) = self.colonne(q, c);
        let h = ((q.y - base) / (sommet - base).max(1.0)).clamp(0.0, 1.0);
        let lourd = lisse01(500.0, 4000.0, sommet - base);
        let ombre = melange(1.0 - 0.6 * lourd, 1.0, h);
        let coiffe = melange(0.26, 1.0, lisse01(0.0, 0.55, h));
        Vec3::new(
            l * poudre * coiffe,
            h.sqrt() * ombre,
            (1.0 - h.sqrt()) * ombre,
        )
    }

    fn sortie_de_case(&self, o: Vec3, dir: Vec3, t: f32) -> f32 {
        let echelle = (1.0 / COTE_M) as f32 * GRILLE as f32;
        let u0 = o.xz() * echelle + 0.5 * GRILLE as f32;
        let du = dir.xz() * echelle;
        let case = (u0 + du * t).floor();
        let mut bord = Vec2::splat(1.0e9);
        if du.x.abs() > 1.0e-7 {
            bord.x = (case.x + if du.x > 0.0 { 1.0 } else { 0.0 } - u0.x) / du.x;
        }
        if du.y.abs() > 1.0e-7 {
            bord.y = (case.y + if du.y > 0.0 { 1.0 } else { 0.0 } - u0.y) / du.y;
        }
        bord.x.min(bord.y).max(t) + 2.0
    }

    /// Parts de lumière, opacité et distance vue, comme `marcher` dans le shader.
    fn marcher(&self, o: Vec3, dir: Vec3, alea: f32, c: &mut Compte) -> (Vec3, f32, f32) {
        let (bas, haut) = (self.carte.bas as f32, self.carte.haut as f32);
        let milieu = (melange(bas, haut, 0.25) - o.y)
            / (if dir.y >= 0.0 { 1.0 } else { -1.0 } * dir.y.abs().max(0.02));
        let rien = (Vec3::ZERO, 0.0, milieu.clamp(200.0, PORTEE_M));
        let dy = if dir.y.abs() < 1e-4 {
            if dir.y >= 0.0 { 1e-4 } else { -1e-4 }
        } else {
            dir.y
        };
        let (ta, tb) = ((bas - o.y) / dy, (haut - o.y) / dy);
        let t0 = ta.min(tb).max(0.0);
        let t1 = ta.max(tb).min(PORTEE_M);
        if t1 <= t0 {
            // Le rayon ne croise jamais la couche : rien, très loin.
            return (Vec3::ZERO, 0.0, PORTEE_M);
        }
        let cos_t = dir.dot(self.soleil);
        let croissance = 1.1 / self.pas as f32;
        let mut t = t0 + (t0 * croissance).max(35.0) * alea;
        let (mut parts, mut trans, mut somme_t, mut somme_w) = (Vec3::ZERO, 1.0f32, 0.0, 0.0);
        let (mut dedans, mut saut, mut pleins) = (false, 0.0f32, 0u32);
        for _ in 0..self.pas + 180 {
            if t >= t1 || trans < 0.012 || pleins >= self.pas {
                break;
            }
            // La référence ne lit la case que hors d'un nuage, pour les sauts horizontaux.
            let case = (self.raccourcis || !dedans).then(|| self.case_a(o, dir, t, c));
            if !dedans && case.is_some_and(|k| !k.0) {
                let dehors = self.sortie_de_case(o, dir, t);
                t = dehors + (dehors * croissance).max(35.0) * alea * 0.5;
                saut = 0.0;
                continue;
            }
            pleins += 1;
            let q = o + dir * t;
            let fin = (t * croissance).max(35.0);
            let lod = (fin / 45.0).log2().clamp(0.0, 2.2);
            let (mut nuage, mut voile) = (true, true);
            if let (true, Some((_, plancher, plafond, voiles))) = (self.raccourcis, case) {
                nuage = q.y > plancher && q.y < plafond;
                voile = voiles;
            }
            let d = if nuage {
                self.densite(q, t < 25000.0, lod, c)
            } else {
                0.0
            };
            let v = if voile { self.voiles(q, c) } else { Vec2::ZERO };
            if d > 0.001 {
                if !dedans {
                    dedans = true;
                    if saut > fin {
                        t = (t - saut + fin).max(t0);
                        continue;
                    }
                }
                let a = 1.0 - (-(d * SIGMA * fin)).exp();
                parts += trans * a * self.lumiere(q, d, cos_t, lod, c);
                somme_t += trans * a * t;
                somme_w += trans * a;
                trans *= 1.0 - a;
            } else {
                dedans = false;
            }
            if v.x + v.y > 0.0001 {
                let a = 1.0 - (-(v.x + v.y) * SIGMA * fin * 4.0).exp();
                let glace = v.y / (v.x + v.y);
                parts +=
                    trans * a * Vec3::new(0.0, 0.35, 0.2).lerp(Vec3::new(0.35, 0.9, 0.1), glace);
                somme_t += trans * a * t;
                somme_w += trans * a;
                trans *= 1.0 - a;
            }
            saut = fin;
            if !dedans {
                saut = (fin * 1.6).min(fin.max(260.0));
            }
            t += saut;
        }
        if somme_w <= 0.0 {
            return rien;
        }
        let loin = somme_t / somme_w;
        let fondu = 1.0 - lisse01(PORTEE_M * 0.7, PORTEE_M, loin);
        (parts * fondu, (1.0 - trans) * fondu, loin)
    }
}

/// Le monde d'un jour d'essai, carte centrée sur l'origine.
fn monde(conditions: Conditions, graine: u64, soleil: Vec3) -> Monde {
    let demi = COTE_M / 2.0;
    let clouds =
        Atmosphere::new(graine, conditions).cumulus_in((-demi, -demi, demi, demi), 3_600.0);
    let cis = cisaillement(&clouds);
    println!(
        "{} nuages, épaisseur max {:.0} m, cisaillement {:.2}",
        clouds.len(),
        clouds.iter().map(|c| c.thickness).fold(0.0, f64::max),
        cis.0.hypot(cis.1)
    );
    Monde {
        carte: dessiner(&clouds, (0.0, 0.0), cis, |_, _| 200.0),
        bruit: cuire_bruit(),
        soleil: soleil.normalize(),
        cisaillement: Vec2::new(cis.0 as f32, -cis.1 as f32),
        // Réglage « léger ».
        pas: 64,
        pas_soleil: 4,
        raccourcis: false,
    }
}

/// Lance un rayon par carré de 8×8 texels du panorama léger, des deux façons. Rend (référence, raccourcis, rayons
/// opaques) et s'arrête à la première différence d'un seul bit.
fn comparer(m: &mut Monde, altitude: f32) -> (Compte, Compte, u32) {
    let (mut reference, mut court, mut vus) = (Compte::default(), Compte::default(), 0);
    let taille = Vec2::new(1024.0, 512.0);
    for y in (0..512u32).step_by(8) {
        for x in (0..1024u32).step_by(8) {
            let pix = Vec2::new(x as f32, y as f32);
            let uv = (pix + 0.5) / taille;
            let az = (uv.x - 0.5) * std::f32::consts::TAU;
            let s = 1.0 - 2.0 * uv.y;
            let el = s.signum() * s.abs().powf(1.0 / 0.7) * std::f32::consts::FRAC_PI_2;
            let dir = Vec3::new(el.cos() * az.sin(), el.sin(), el.cos() * az.cos());
            let alea = (pix.dot(Vec2::new(0.754_877_7, 0.569_840_3))).fract();
            let o = Vec3::new(0.0, altitude, 0.0);
            m.raccourcis = false;
            let a = m.marcher(o, dir, alea, &mut reference);
            m.raccourcis = true;
            let b = m.marcher(o, dir, alea, &mut court);
            let bits = |r: (Vec3, f32, f32)| [r.0.x, r.0.y, r.0.z, r.1, r.2].map(f32::to_bits);
            assert_eq!(
                bits(a),
                bits(b),
                "rayon {x},{y} depuis {altitude} m : {a:?} {b:?}"
            );
            vus += u32::from(a.1 > 0.0);
        }
    }
    (reference, court, vus)
}

/// `cargo test -p fg-rendu -- marche --nocapture` affiche les comptes.
#[test]
fn les_raccourcis_de_la_grille_ne_changent_aucun_bit_et_evitent_des_lectures() {
    let mut chargee = Conditions::belle_journee();
    (chargee.zi, chargee.lcl) = (2_400.0, 1_400.0);
    let jours = [
        (
            "belle journée",
            Conditions::belle_journee(),
            5,
            Vec3::new(0.3, 0.8, -0.4),
        ),
        (
            "cumulus nombreux, soir",
            chargee,
            11,
            Vec3::new(0.9, 0.12, 0.1),
        ),
        (
            "orage",
            Conditions::orageuse(),
            5,
            Vec3::new(0.3, 0.8, -0.4),
        ),
    ];
    for (nom, conditions, graine, soleil) in jours {
        let mut m = monde(conditions, graine, soleil);
        for altitude in [700.0, 1_900.0, 3_500.0] {
            let (a, b, vus) = comparer(&mut m, altitude);
            println!(
                "{nom}, {altitude} m : {vus}/8192 rayons voient un nuage ; lectures filtrées {} -> {} ({:.0} %), cases {} -> {}",
                a.filtrees,
                b.filtrees,
                100.0 * b.filtrees as f64 / a.filtrees as f64,
                a.cases,
                b.cases
            );
            assert!(
                vus > 50,
                "{nom} : scène vide, la comparaison ne prouve rien"
            );
            assert!(b.filtrees < a.filtrees, "{nom} à {altitude} m");
        }
    }
}
