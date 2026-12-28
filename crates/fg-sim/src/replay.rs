//! Fichier de rejeu (ADR 0004 §2.7) : le scénario, les commandes de chaque pas (compressées par plages) et
//! l'empreinte de l'état final. Rejouer le fichier avec le même binaire doit redonner exactement cette empreinte.
//!
//! Format (petit-boutiste) : magie `FGR1`, schéma u16 (12), graine u64, 5 f64 de conditions (zi, w*, vent est, vent nord,
//! déclenchement) + lcl f64 + turbulence f64, départ (hauteur sol f64, heure f64, position x f64, position y f64, cap f64), difficulté (6 octets de drapeaux + limite
//! d'inclinaison f64 + échelle thermique f64), modèle de vol u8, remorquage (u8 présent ; si 1 : remorqueur u8, câble f64, largage f64, faible maillon f64, panne du remorqueur f64 : −1 si aucune, départ au sol u8), nombre de pas u64, nombre de plages u32,
//! motoplaneur u8 (groupe motopropulseur présent), ballast d'eau au départ f64 (kg), plages (14 × f64 de commandes : roulis, tangage,
//! aérofreins, palonnier, largage, mât, contact, gaz, volets, train, vidange du ballast, virage, gaz et tangage du remorqueur piloté par le joueur + u32 de répétitions), empreinte u64,
//! CRC-32 u32 de tout ce qui précède. Les schémas 1 à 11 ne sont plus lus (le 12 ajoute les gaz et le tangage du remorqueur piloté par le joueur ; le 11 ajoutait le virage du remorqueur piloté par le joueur ; le 10 ajoutait le cap de piste ; le 9 ajoutait le ballast, les volets, le train et la vidange).

use fg_atmo::{Conditions, ciel::Ciel};
use fg_vol::Controls;
use fg_zone::tile::crc32;

use crate::{Difficulty, FlightModel, Recording, Scenario, TowSetup};

const MAGIC: [u8; 4] = *b"FGR1";
/// 17 : le ciel d'altitude (nuages, orages) est enregistré avec les conditions.
const SCHEMA: u16 = 17;

/// Longueur maximale acceptée d'un enregistrement : 12 heures de vol, bien au-delà d'un vol à voile réel (record du monde
/// d'environ 14 h de distance libre, dont une partie hors simulateur).
const MAX_PAS_ENREGISTRES: usize = (12.0 * 3600.0 / fg_base::DT) as usize;

#[derive(Debug, PartialEq)]
pub enum ReplayError {
    TooShort,
    BadMagic,
    UnsupportedSchema(u16),
    BadCrc,
    Inconsistent,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Replay {
    pub scenario: Scenario,
    pub controls: Recording,
    /// Empreinte de l'état final, calculée à l'enregistrement.
    pub fingerprint: u64,
}

impl Replay {
    /// Enregistre : rejoue les commandes une fois pour obtenir l'empreinte de référence.
    pub fn record(scenario: Scenario, controls: Recording) -> Self {
        let fingerprint = controls.replay(scenario);
        Self {
            scenario,
            controls,
            fingerprint,
        }
    }

    /// Rejoue et compare à l'empreinte enregistrée.
    pub fn verify(&self) -> bool {
        self.controls.replay(self.scenario) == self.fingerprint
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let sc = &self.scenario;
        let mut o = Vec::new();
        o.extend_from_slice(&MAGIC);
        o.extend_from_slice(&SCHEMA.to_le_bytes());
        o.extend_from_slice(&sc.seed.to_le_bytes());
        let c = &sc.conditions;
        let ciel = &c.ciel;
        for v in [
            ciel.t_sol,
            ciel.inversion,
            ciel.gradient,
            ciel.humidite,
            ciel.tropopause,
        ] {
            o.extend_from_slice(&v.to_le_bytes());
        }
        o.push(u8::from(ciel.vent_haut.is_some()));
        for (u, v) in ciel.vent_haut.unwrap_or_default() {
            o.extend_from_slice(&u.to_le_bytes());
            o.extend_from_slice(&v.to_le_bytes());
        }
        for v in [
            c.zi,
            c.wstar,
            c.wind.0,
            c.wind.1,
            c.trigger,
            c.lcl,
            c.turbulence,
            sc.start_agl,
            sc.start_time,
            sc.start_xy.0,
            sc.start_xy.1,
            sc.start_heading,
        ] {
            o.extend_from_slice(&v.to_le_bytes());
        }
        let d = &sc.difficulty;
        o.extend_from_slice(&[
            d.stall_protection as u8,
            d.overspeed_protection as u8,
            d.bank_limit_deg.is_some() as u8,
            d.show_hints as u8,
            d.hard_landing_is_fatal as u8,
            d.auto_rudder as u8,
        ]);
        o.extend_from_slice(&d.bank_limit_deg.unwrap_or(0.0).to_le_bytes());
        o.extend_from_slice(&d.thermal_scale.to_le_bytes());
        o.push(sc.model as u8);
        match sc.tow {
            Some(w) => {
                o.push(1);
                o.push(w.tug as u8);
                for v in [
                    w.rope_m,
                    w.release_agl,
                    w.weak_link_n,
                    w.tug_failure_at_s.unwrap_or(-1.0),
                    w.rope_break_at_s.unwrap_or(-1.0),
                ] {
                    o.extend_from_slice(&v.to_le_bytes());
                }
                o.push(w.ground_start as u8);
                o.push(w.ground_cycle as u8);
                o.push(w.tug_6dof as u8);
            }
            None => o.push(0),
        }
        o.push(sc.powered as u8);
        o.push(sc.airframe as u8);
        o.extend_from_slice(&sc.water_kg.to_le_bytes());

        // Plages de commandes identiques consécutives.
        let mut runs: Vec<(Controls, u32)> = Vec::new();
        for c in &self.controls.controls {
            match runs.last_mut() {
                Some((last, n)) if last == c && *n < u32::MAX => *n += 1,
                _ => runs.push((*c, 1)),
            }
        }
        o.extend_from_slice(&(self.controls.controls.len() as u64).to_le_bytes());
        o.extend_from_slice(&(runs.len() as u32).to_le_bytes());
        for (c, n) in &runs {
            for v in [
                c.roll,
                c.pitch,
                c.airbrake,
                c.rudder,
                c.release,
                c.mast,
                c.ignition,
                c.throttle,
                c.flap,
                c.gear,
                c.dump_water,
                c.tug_turn,
                c.tug_throttle,
                c.tug_pitch,
                c.tow_ready,
                c.tow_abort,
            ] {
                o.extend_from_slice(&v.to_le_bytes());
            }
            o.extend_from_slice(&n.to_le_bytes());
        }
        o.extend_from_slice(&self.fingerprint.to_le_bytes());
        let crc = crc32(&o);
        o.extend_from_slice(&crc.to_le_bytes());
        o
    }

    pub fn from_bytes(b: &[u8]) -> Result<Self, ReplayError> {
        if b.len() < 10 {
            return Err(ReplayError::TooShort);
        }
        if b[..4] != MAGIC {
            return Err(ReplayError::BadMagic);
        }
        let body = &b[..b.len() - 4];
        let stored = u32::from_le_bytes(
            b[b.len() - 4..]
                .try_into()
                .map_err(|_| ReplayError::TooShort)?,
        );
        if crc32(body) != stored {
            return Err(ReplayError::BadCrc);
        }
        let mut r = Reader { b: body, p: 4 };
        let schema = r.u16()?;
        if schema != SCHEMA {
            return Err(ReplayError::UnsupportedSchema(schema));
        }
        let seed = r.u64()?;
        let mut ciel = Ciel {
            t_sol: r.f64()?,
            inversion: r.f64()?,
            gradient: r.f64()?,
            humidite: r.f64()?,
            tropopause: r.f64()?,
            vent_haut: None,
        };
        let en_altitude = r.u8()? != 0;
        let haut = [
            (r.f64()?, r.f64()?),
            (r.f64()?, r.f64()?),
            (r.f64()?, r.f64()?),
        ];
        ciel.vent_haut = en_altitude.then_some(haut);
        let conditions = Conditions {
            ciel,
            zi: r.f64()?,
            wstar: r.f64()?,
            wind: (r.f64()?, r.f64()?),
            trigger: r.f64()?,
            lcl: r.f64()?,
            turbulence: r.f64()?,
        };
        let (start_agl, start_time) = (r.f64()?, r.f64()?);
        let start_xy = (r.f64()?, r.f64()?);
        let start_heading = r.f64()?;
        let flags = [r.u8()?, r.u8()?, r.u8()?, r.u8()?, r.u8()?, r.u8()?];
        let bank = r.f64()?;
        let thermal_scale = r.f64()?;
        let difficulty = Difficulty {
            stall_protection: flags[0] != 0,
            overspeed_protection: flags[1] != 0,
            bank_limit_deg: (flags[2] != 0).then_some(bank),
            thermal_scale,
            show_hints: flags[3] != 0,
            hard_landing_is_fatal: flags[4] != 0,
            auto_rudder: flags[5] != 0,
        };
        let model = match r.u8()? {
            0 => FlightModel::PointMass,
            1 => FlightModel::Rigid,
            _ => return Err(ReplayError::Inconsistent),
        };
        let tow = match r.u8()? {
            0 => None,
            1 => {
                let kind =
                    fg_vol::tug::TugKind::from_u8(r.u8()?).ok_or(ReplayError::Inconsistent)?;
                Some(TowSetup {
                    tug: kind,
                    rope_m: r.f64()?,
                    release_agl: r.f64()?,
                    weak_link_n: r.f64()?,
                    tug_failure_at_s: Some(r.f64()?).filter(|v| *v >= 0.0),
                    rope_break_at_s: Some(r.f64()?).filter(|v| *v >= 0.0),
                    ground_start: r.u8()? != 0,
                    ground_cycle: r.u8()? != 0,
                    tug_6dof: r.u8()? != 0,
                    separation: None,
                    heading: start_heading,
                })
            }
            _ => return Err(ReplayError::Inconsistent),
        };
        let powered = r.u8()? != 0;
        let airframe = crate::AirframeKind::from_u8(r.u8()?).ok_or(ReplayError::Inconsistent)?;
        let water_kg = r.f64()?;
        let total = r.u64()? as usize;
        // Un fichier forgé (CRC recalculé) pourrait annoncer des centaines de millions de pas : chaque pas pèse 128 octets une
        // fois déployé, soit plusieurs gigaoctets pour quelques centaines d'octets de fichier. On refuse avant d'allouer.
        if total > MAX_PAS_ENREGISTRES {
            return Err(ReplayError::Inconsistent);
        }
        let n_runs = r.u32()? as usize;
        let mut controls = Vec::with_capacity(total.min(1 << 20));
        for _ in 0..n_runs {
            let c = Controls {
                roll: r.f64()?,
                pitch: r.f64()?,
                airbrake: r.f64()?,
                rudder: r.f64()?,
                release: r.f64()?,
                mast: r.f64()?,
                ignition: r.f64()?,
                throttle: r.f64()?,
                flap: r.f64()?,
                gear: r.f64()?,
                dump_water: r.f64()?,
                tug_turn: r.f64()?,
                tug_throttle: r.f64()?,
                tug_pitch: r.f64()?,
                tow_ready: r.f64()?,
                tow_abort: r.f64()?,
            };
            let n = r.u32()? as usize;
            if controls.len() + n > total {
                return Err(ReplayError::Inconsistent);
            }
            controls.extend(std::iter::repeat_n(c, n));
        }
        if controls.len() != total {
            return Err(ReplayError::Inconsistent);
        }
        let fingerprint = r.u64()?;
        Ok(Self {
            scenario: Scenario {
                seed,
                conditions,
                start_agl,
                start_xy,
                start_heading,
                start_time,
                difficulty,
                model,
                airframe,
                tow,
                powered,
                water_kg,
            },
            controls: Recording { controls },
            fingerprint,
        })
    }
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], ReplayError> {
        let s = self
            .b
            .get(self.p..self.p + n)
            .ok_or(ReplayError::TooShort)?;
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, ReplayError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, ReplayError> {
        Ok(u16::from_le_bytes(
            self.take(2)?
                .try_into()
                .map_err(|_| ReplayError::TooShort)?,
        ))
    }
    fn u32(&mut self) -> Result<u32, ReplayError> {
        Ok(u32::from_le_bytes(
            self.take(4)?
                .try_into()
                .map_err(|_| ReplayError::TooShort)?,
        ))
    }
    fn u64(&mut self) -> Result<u64, ReplayError> {
        Ok(u64::from_le_bytes(
            self.take(8)?
                .try_into()
                .map_err(|_| ReplayError::TooShort)?,
        ))
    }
    fn f64(&mut self) -> Result<f64, ReplayError> {
        Ok(f64::from_le_bytes(
            self.take(8)?
                .try_into()
                .map_err(|_| ReplayError::TooShort)?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_base::DT;

    fn vol(secondes: f64) -> Recording {
        let n = (secondes / DT) as usize;
        Recording {
            controls: (0..n)
                .map(|i| {
                    let t = i as f64 * DT;
                    // Des plages constantes (comme un vrai pilote) avec quelques changements.
                    Controls {
                        roll: ((t / 20.0) as i64 % 3 - 1) as f64 * 0.5,
                        pitch: if t > 30.0 { 0.2 } else { 0.0 },
                        airbrake: 0.0,
                        rudder: if t > 45.0 { -0.1 } else { 0.0 },
                        release: 0.0,
                        mast: 0.0,
                        ignition: 0.0,
                        throttle: 0.0,
                        // Volets, train et vidange changent en cours de vol : ils doivent survivre à l'aller-retour.
                        flap: if t > 10.0 { 0.5 } else { 0.0 },
                        gear: if t > 20.0 { 0.0 } else { 1.0 },
                        dump_water: if t > 15.0 { 1.0 } else { 0.0 },
                        tug_turn: if t > 12.0 { -0.4 } else { 0.0 },
                        // Gaz et tangage du remorqueur : doivent survivre à l'aller-retour.
                        tug_throttle: if t > 18.0 { 0.35 } else { 1.0 },
                        tug_pitch: if t > 22.0 { -0.6 } else { 0.0 },
                        tow_ready: 0.0,
                        tow_abort: 0.0,
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn le_modele_6_ddl_survit_a_l_aller_retour() {
        let r = Replay::record(Scenario::rigid(), vol(30.0));
        let relu = Replay::from_bytes(&r.to_bytes()).expect("relisible");
        assert_eq!(relu.scenario.model, FlightModel::Rigid);
        assert!(relu.verify(), "le rejeu du corps rigide doit être exact");
    }

    #[test]
    fn le_ballast_les_volets_et_le_train_survivent_a_l_aller_retour() {
        let sc = Scenario {
            water_kg: 100.0,
            ..Scenario::rigid()
        };
        let r = Replay::record(sc, vol(40.0));
        let relu = Replay::from_bytes(&r.to_bytes()).expect("relisible");
        assert_eq!(relu.scenario.water_kg, 100.0);
        assert_eq!(relu, r);
        let c = relu.controls.controls.last().unwrap();
        assert_eq!((c.flap, c.gear, c.dump_water), (0.5, 0.0, 1.0));
        assert!(relu.verify(), "le rejeu avec ballast doit être exact");
        // Sans l'eau du scénario, l'empreinte finale n'est plus la même : la masse fait partie du rejeu.
        let sans_eau = Scenario::rigid();
        assert_ne!(r.controls.replay(sc), r.controls.replay(sans_eau));
    }

    #[test]
    fn les_gaz_et_le_tangage_du_remorqueur_pilote_se_rejouent_exactement() {
        // Un remorquage où le joueur pilote le remorqueur : gaz réduits, tangage, virage. Les trois commandes entrent
        // dans le fichier (schéma 12) et dans l'état rejoué.
        let n = (14.0 / DT) as usize;
        let commandes = |gaz_final: f64| Recording {
            controls: (0..n)
                .map(|i| {
                    let t = i as f64 * DT;
                    Controls {
                        tug_throttle: if t > 6.0 { gaz_final } else { 1.0 },
                        tug_pitch: if t > 9.0 { 0.5 } else { 0.0 },
                        tug_turn: if t > 11.0 { 0.3 } else { 0.0 },
                        ..Default::default()
                    }
                })
                .collect(),
        };
        let r = Replay::record(Scenario::remorque(), commandes(0.4));
        let relu = Replay::from_bytes(&r.to_bytes()).expect("relisible");
        assert_eq!(relu, r);
        let c = relu.controls.controls.last().unwrap();
        assert_eq!((c.tug_throttle, c.tug_pitch, c.tug_turn), (0.4, 0.5, 0.3));
        assert!(
            relu.verify(),
            "le rejeu du remorqueur piloté doit être exact"
        );
        // Les gaz du remorqueur changent bien l'état final.
        assert_ne!(
            r.fingerprint,
            Replay::record(Scenario::remorque(), commandes(1.0)).fingerprint
        );
    }

    #[test]
    fn la_rupture_programmee_du_cable_se_rejoue_exactement() {
        let mut sc = Scenario::remorque();
        sc.tow = Some(TowSetup {
            rope_break_at_s: Some(6.0),
            ..sc.tow.expect("scénario de remorquage")
        });
        let r = Replay::record(sc, vol(10.0));
        let relu = Replay::from_bytes(&r.to_bytes()).expect("relisible");
        assert_eq!(relu.scenario.tow.unwrap().rope_break_at_s, Some(6.0));
        assert!(relu.verify(), "le rejeu avec rupture doit être exact");
        // Sans la rupture, l'état final diffère : le champ fait bien partie du rejeu.
        let sans = Scenario::remorque();
        assert_ne!(r.fingerprint, Replay::record(sans, vol(10.0)).fingerprint);
    }

    #[test]
    fn un_ancien_schema_n_est_plus_lu() {
        let r = Replay::record(Scenario::demo(), vol(2.0));
        let mut b = r.to_bytes();
        b[4..6].copy_from_slice(&8u16.to_le_bytes());
        // Le CRC est recalculé : seul le schéma est refusé.
        let n = b.len() - 4;
        let crc = crc32(&b[..n]);
        b[n..].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(
            Replay::from_bytes(&b),
            Err(ReplayError::UnsupportedSchema(8))
        );
    }

    #[test]
    fn aller_retour_et_verification() {
        let r = Replay::record(Scenario::demo(), vol(60.0));
        let b = r.to_bytes();
        let relu = Replay::from_bytes(&b).expect("relisible");
        assert_eq!(relu, r);
        assert!(
            relu.verify(),
            "le rejeu du fichier relu doit redonner l'empreinte enregistrée"
        );
    }

    #[test]
    fn compression_par_plages() {
        let r = Replay::record(Scenario::demo(), vol(60.0));
        let brut = r.controls.controls.len() * 32;
        assert!(
            r.to_bytes().len() * 50 < brut,
            "{} octets contre {brut} bruts",
            r.to_bytes().len()
        );
    }

    #[test]
    fn une_empreinte_truquee_est_detectee() {
        let mut r = Replay::record(Scenario::demo(), vol(10.0));
        r.fingerprint ^= 1;
        let relu = Replay::from_bytes(&r.to_bytes()).unwrap();
        assert!(!relu.verify());
    }

    #[test]
    fn fichier_corrompu_ou_inconnu() {
        let r = Replay::record(Scenario::decouverte(), vol(5.0));
        let mut b = r.to_bytes();
        b[20] ^= 0xFF;
        assert_eq!(Replay::from_bytes(&b), Err(ReplayError::BadCrc));
        assert_eq!(Replay::from_bytes(&b[..5]), Err(ReplayError::TooShort));
        let mut m = r.to_bytes();
        m[0] = b'Z';
        assert_eq!(Replay::from_bytes(&m), Err(ReplayError::BadMagic));
        // La difficulté Découverte survit à l'aller-retour (limite d'inclinaison comprise).
        let ok = Replay::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(ok.scenario.difficulty, Difficulty::decouverte());
    }

    /// Rejeu à la taille réelle, mais dont le champ de longueur annonce `faux_total` pas ; CRC recalculé donc valide.
    fn rejeu_forge(faux_total: u64) -> Vec<u8> {
        let r = Replay::record(Scenario::decouverte(), vol(2.0));
        let b = r.to_bytes();
        let vrai = r.controls.controls.len() as u64;
        // Dernière plage : sa longueur est le u32 juste avant l'empreinte (8 octets) et le CRC (4 octets).
        let fin = b.len() - 4 - 8;
        let derniere = u32::from_le_bytes(b[fin - 4..fin].try_into().unwrap()) as u64;
        let mut f = b[..b.len() - 4].to_vec();
        // Champ « total » : le u64 qui vaut `vrai` et que suit le nombre de plages.
        let motif = vrai.to_le_bytes();
        let pos = (0..f.len() - 8)
            .find(|&i| f[i..i + 8] == motif)
            .expect("champ total");
        f[pos..pos + 8].copy_from_slice(&faux_total.to_le_bytes());
        let nouvelle = (faux_total - (vrai - derniere)) as u32;
        let n = f.len() - 8;
        f[n - 4..n].copy_from_slice(&nouvelle.to_le_bytes());
        let crc = crc32(&f);
        f.extend_from_slice(&crc.to_le_bytes());
        f
    }

    #[test]
    fn un_fichier_forge_qui_annonce_des_centaines_de_millions_de_pas_est_refuse_sans_allouer() {
        // 300 millions de pas déployés pèseraient 38 Go : refusé avant toute allocation.
        let f = rejeu_forge(300_000_000);
        assert_eq!(Replay::from_bytes(&f), Err(ReplayError::Inconsistent));
        // Juste au-dessus de la borne : refusé aussi ; la borne elle-même n'est pas testée (elle allouerait 1,3 Go).
        let f = rejeu_forge(MAX_PAS_ENREGISTRES as u64 + 1);
        assert_eq!(Replay::from_bytes(&f), Err(ReplayError::Inconsistent));
    }

    #[test]
    fn la_borne_de_longueur_laisse_passer_les_vrais_enregistrements() {
        // Un vol d'une heure à 240 Hz est loin sous la borne de 12 h.
        const { assert!(3600 * 240 < MAX_PAS_ENREGISTRES) };
        let r = Replay::record(Scenario::decouverte(), vol(2.0));
        assert!(Replay::from_bytes(&r.to_bytes()).is_ok());
    }
}
