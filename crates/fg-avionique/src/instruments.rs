//! Suite d'instruments réutilisables (NG-13) : anémomètre IAS/TAS, altimètre calé au QNH,
//! variomètre TE filtré, compas, bus batterie, radio VHF hors ligne, FLARM simulé et calculateur MacCready.

use glam::DVec3;

use crate::{LowPass, polar_sink, speed_to_fly};

/// Gradient barométrique standard au niveau de la mer (m / hPa) : R·T0 / (g·M·P0).
const HPA_TO_M: f64 = 8.432;
pub const QNE_HPA: f64 = 1013.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Altimeter {
    pub qnh_hpa: f64,
}

impl Default for Altimeter {
    fn default() -> Self {
        Self { qnh_hpa: QNE_HPA }
    }
}

impl Altimeter {
    pub fn set_qnh(&mut self, hpa: f64) {
        if hpa.is_finite() {
            self.qnh_hpa = hpa.clamp(940.0, 1050.0);
        }
    }

    pub fn adjust_qnh(&mut self, delta_hpa: f64) {
        if delta_hpa.is_finite() {
            self.set_qnh(self.qnh_hpa + delta_hpa);
        }
    }

    /// Calage QFE au sol pour afficher 0 m à l'altitude géométrique donnée.
    pub fn zero_qfe(&mut self, true_alt_m: f64) {
        if true_alt_m.is_finite() {
            self.set_qnh(QNE_HPA - true_alt_m / HPA_TO_M);
        }
    }

    /// Altitude barométrique indiquée (m) compte tenu du calage QNH courant.
    pub fn indicated_altitude_m(&self, true_alt_m: f64) -> f64 {
        if !true_alt_m.is_finite() {
            return 0.0;
        }
        true_alt_m + (self.qnh_hpa - QNE_HPA) * HPA_TO_M
    }
}

/// Convertit une vitesse vraie (TAS, m/s) et une altitude géométrique (m) en vitesse indiquée IAS (km/h).
pub fn indicated_airspeed_kmh(tas_ms: f64, altitude_m: f64) -> f64 {
    if !tas_ms.is_finite() || !altitude_m.is_finite() {
        return 0.0;
    }
    let sigma =
        (fg_base::geo::isa::density(altitude_m.max(0.0)) / fg_base::geo::isa::RHO0).max(0.05);
    (tas_ms.max(0.0) * sigma.sqrt()) * 3.6
}

/// Bus électrique et batterie 12 V d'un planeur (alimente LX9000, FLARM et radio VHF, pas les Winter pneumatiques).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvionicsBus {
    pub master_on: bool,
    pub capacity_ah: f64,
    pub remaining_ah: f64,
    pub draw_a: f64,
    pub voltage_v: f64,
}

impl Default for AvionicsBus {
    fn default() -> Self {
        Self {
            master_on: true,
            capacity_ah: 7.0,
            remaining_ah: 7.0,
            draw_a: 1.65,
            voltage_v: 12.7,
        }
    }
}

impl AvionicsBus {
    pub fn step(&mut self, dt_s: f64) {
        let dt = if dt_s.is_finite() && dt_s > 0.0 {
            dt_s
        } else {
            0.0
        };
        if self.master_on {
            self.remaining_ah = (self.remaining_ah - self.draw_a * dt / 3600.0).max(0.0);
        }
        let soc = (self.remaining_ah / self.capacity_ah.max(0.1)).clamp(0.0, 1.0);
        let load_drop = if self.master_on {
            0.12 * self.draw_a
        } else {
            0.0
        };
        self.voltage_v = if self.remaining_ah <= 0.01 {
            9.2
        } else {
            (11.1 + 1.8 * soc - load_drop).clamp(9.2, 13.2)
        };
    }

    pub fn alive(&self) -> bool {
        self.master_on && self.voltage_v >= 10.2
    }

    pub fn low_voltage(&self) -> bool {
        self.master_on && self.voltage_v < 11.4
    }
}

/// Fréquences vol à voile françaises standards (kHz).
pub const VHF_PRESETS_KHZ: &[u32] = &[
    123_500, // Auto-info France
    122_400, // Saint-Auban / fréquence club type
    130_100, // Montagne / Alpes
    129_975, // Vol à voile Alpes
    118_700, // Terrain régional type
];

/// Poste radio VHF 8.33 kHz simulé hors ligne.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VhfRadio {
    pub active_khz: u32,
    pub standby_khz: u32,
    pub preset_idx: usize,
    pub ptt: bool,
}

impl Default for VhfRadio {
    fn default() -> Self {
        Self {
            active_khz: 123_500,
            standby_khz: 122_400,
            preset_idx: 1,
            ptt: false,
        }
    }
}

impl VhfRadio {
    pub fn swap(&mut self) {
        std::mem::swap(&mut self.active_khz, &mut self.standby_khz);
    }

    pub fn next_preset(&mut self) {
        self.preset_idx = (self.preset_idx + 1) % VHF_PRESETS_KHZ.len();
        self.standby_khz = VHF_PRESETS_KHZ[self.preset_idx];
    }

    pub fn format_mhz(khz: u32) -> String {
        format!("{:.3}", khz as f64 / 1000.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FlarmAlertLevel {
    None,
    Traffic,
    Advisory,
    Alert,
    Alarm,
}

#[derive(Clone, Copy, Debug)]
pub struct FlarmTarget {
    pub pos: DVec3,
    pub vel: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlarmReading {
    pub level: FlarmAlertLevel,
    pub dist_m: f64,
    pub rel_bearing_deg: f64,
    pub alt_diff_m: f64,
    pub ttc_s: f64,
}

impl Default for FlarmReading {
    fn default() -> Self {
        Self {
            level: FlarmAlertLevel::None,
            dist_m: f64::INFINITY,
            rel_bearing_deg: 0.0,
            alt_diff_m: 0.0,
            ttc_s: f64::INFINITY,
        }
    }
}

/// Détecteur anti-collision FLARM simulé : évalue la distance de rapprochement (CPA) sur horizon 20 s.
#[derive(Clone, Copy, Debug, Default)]
pub struct FlarmRadar;

impl FlarmRadar {
    pub fn evaluate(
        own_pos: DVec3,
        own_vel: DVec3,
        own_heading_rad: f64,
        targets: &[FlarmTarget],
        powered: bool,
    ) -> FlarmReading {
        if !powered || !own_pos.is_finite() || !own_vel.is_finite() {
            return FlarmReading::default();
        }
        let mut best = FlarmReading::default();
        for tgt in targets {
            if !tgt.pos.is_finite() || !tgt.vel.is_finite() {
                continue;
            }
            let dp = tgt.pos - own_pos;
            let dist = dp.length();
            let horiz_dist = dp.truncate().length();
            if dist > 4_500.0 {
                continue;
            }
            let dv = tgt.vel - own_vel;
            let dv2 = dv.length_squared();
            let ttc = if dv2 > 0.25 {
                (-dp.dot(dv) / dv2).clamp(0.0, 25.0)
            } else {
                0.0
            };
            let cpa_dist = (dp + dv * ttc).length();
            let dz = dp.z.abs();

            let level = if ttc > 0.0 && ttc <= 10.0 && cpa_dist < 140.0 && dz < 110.0 {
                FlarmAlertLevel::Alarm
            } else if ttc > 0.0 && ttc <= 18.0 && cpa_dist < 240.0 && dz < 160.0 {
                FlarmAlertLevel::Alert
            } else if horiz_dist < 1_200.0 && dz < 250.0 {
                FlarmAlertLevel::Advisory
            } else {
                FlarmAlertLevel::Traffic
            };

            let target_az = dp.y.atan2(dp.x);
            let rel_rad = (own_heading_rad - target_az + std::f64::consts::PI)
                .rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;

            if level > best.level || (level == best.level && dist < best.dist_m) {
                best = FlarmReading {
                    level,
                    dist_m: dist,
                    rel_bearing_deg: rel_rad.to_degrees(),
                    alt_diff_m: dp.z,
                    ttc_s: ttc,
                };
            }
        }
        best
    }
}

/// État agrégé et réutilisable des instruments de bord (NG-13).
#[derive(Clone, Debug)]
pub struct InstrumentSuite {
    pub altimeter: Altimeter,
    pub te_vario_filter: LowPass,
    pub bus: AvionicsBus,
    pub radio: VhfRadio,
    pub mc_ms: f64,
    pub ias_kmh: f64,
    pub tas_kmh: f64,
    pub indicated_alt_m: f64,
    pub te_vario_ms: f64,
    pub compass_deg: f64,
    pub stf_kmh: f64,
    pub current_ld: f64,
    pub flarm: FlarmReading,
}

impl Default for InstrumentSuite {
    fn default() -> Self {
        Self {
            altimeter: Altimeter::default(),
            te_vario_filter: LowPass::new(0.8),
            bus: AvionicsBus::default(),
            radio: VhfRadio::default(),
            mc_ms: 0.5,
            ias_kmh: 0.0,
            tas_kmh: 0.0,
            indicated_alt_m: 0.0,
            te_vario_ms: 0.0,
            compass_deg: 0.0,
            stf_kmh: 105.0,
            current_ld: 34.0,
            flarm: FlarmReading::default(),
        }
    }
}

impl InstrumentSuite {
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt_s: f64,
        pos: DVec3,
        vel: DVec3,
        tas_ms: f64,
        raw_te_vario: f64,
        heading_rad: f64,
        headwind_ms: f64,
        targets: &[FlarmTarget],
    ) {
        let dt = if dt_s.is_finite() && dt_s > 0.0 {
            dt_s
        } else {
            1.0 / 60.0
        };
        self.bus.step(dt);
        self.tas_kmh = if tas_ms.is_finite() {
            tas_ms.max(0.0) * 3.6
        } else {
            0.0
        };
        self.ias_kmh = indicated_airspeed_kmh(tas_ms, pos.z);
        self.indicated_alt_m = self.altimeter.indicated_altitude_m(pos.z);
        let te_in = if raw_te_vario.is_finite() {
            raw_te_vario
        } else {
            0.0
        };
        self.te_vario_ms = self.te_vario_filter.push(te_in, dt);
        self.compass_deg = (90.0 - heading_rad.to_degrees()).rem_euclid(360.0);

        let powered = self.bus.alive();
        if powered {
            let v_stf = speed_to_fly(self.mc_ms.clamp(0.0, 5.0), self.te_vario_ms, headwind_ms);
            self.stf_kmh = v_stf * 3.6;
            let sink = polar_sink(tas_ms.max(15.0));
            self.current_ld = (tas_ms.max(15.0) / sink.max(0.1)).clamp(1.0, 99.0);
        }
        self.flarm = FlarmRadar::evaluate(pos, vel, heading_rad, targets, powered);
    }

    pub fn step_mc(&mut self) {
        self.mc_ms = if self.mc_ms >= 3.9 {
            0.0
        } else {
            (self.mc_ms + 0.5).clamp(0.0, 4.0)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ng13_qnh_altimetre_et_ias_isa_coherents() {
        let mut alt = Altimeter::default();
        assert!((alt.indicated_altitude_m(1000.0) - 1000.0).abs() < 1e-6);
        alt.adjust_qnh(10.0);
        assert!(alt.indicated_altitude_m(1000.0) > 1080.0);
        alt.zero_qfe(200.0);
        assert!(alt.indicated_altitude_m(200.0).abs() < 1e-6);

        // À 3000 m d'altitude, l'IAS est inférieure à la TAS (~86 % de TAS).
        let tas = 30.0;
        let ias0 = indicated_airspeed_kmh(tas, 0.0);
        let ias3000 = indicated_airspeed_kmh(tas, 3000.0);
        assert!((ias0 - 108.0).abs() < 0.1);
        assert!(ias3000 < ias0 * 0.90 && ias3000 > ias0 * 0.80);
    }

    #[test]
    fn ng13_bus_batterie_radio_et_flarm() {
        let mut bus = AvionicsBus::default();
        assert!(bus.alive());
        for _ in 0..3600 {
            bus.step(1.0);
        }
        assert!(bus.remaining_ah < 6.0 && bus.voltage_v < 12.7);
        bus.master_on = false;
        assert!(!bus.alive());

        let mut radio = VhfRadio::default();
        let old = radio.active_khz;
        radio.swap();
        assert_eq!(radio.standby_khz, old);
        assert_eq!(VhfRadio::format_mhz(123_500), "123.500");

        let tgt = FlarmTarget {
            pos: DVec3::new(150.0, 0.0, 1000.0),
            vel: DVec3::new(-25.0, 0.0, 0.0),
        };
        let reading = FlarmRadar::evaluate(
            DVec3::new(0.0, 0.0, 1000.0),
            DVec3::new(25.0, 0.0, 0.0),
            0.0,
            &[tgt],
            true,
        );
        assert_eq!(reading.level, FlarmAlertLevel::Alarm);
        assert_eq!(
            FlarmRadar::evaluate(
                DVec3::new(0.0, 0.0, 1000.0),
                DVec3::new(25.0, 0.0, 0.0),
                0.0,
                &[tgt],
                false,
            )
            .level,
            FlarmAlertLevel::None
        );
    }
}
