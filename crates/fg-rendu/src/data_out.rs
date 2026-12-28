//! Sorties de données du simulateur vers l'extérieur :
//! - `--nmea [ip:port]` : phrases NMEA (RMC, GGA, LXWP0) en UDP à 5 Hz, que XCSoar (ou tout ordinateur de bord) lit comme un
//!   GPS et un variomètre ; par défaut `127.0.0.1:4353`. Le port est à régler dans XCSoar (appareil UDP) : NON VÉRIFIÉ avec
//!   XCSoar ici.
//! - `--igc [dossier]` : trace IGC de **simulation** (jamais homologuée FAI), un point par seconde de partie, réécrite toutes
//!   les 10 s dans `traces/` par défaut.
//!
//! La position géographique vient de l'origine Lambert-93 du relief réel (`--lyon`) ; avec le terrain d'essai, l'origine est
//! fictive (on la pose sur Corbas) et la position envoyée n'a pas de sens géographique.

use std::{
    net::{SocketAddr, ToSocketAddrs, UdpSocket},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use bevy::prelude::*;
use fg_es::{FeedSample, GeoAnchor, IgcWriter};

use crate::Clock;

pub const DEFAULT_NMEA: &str = "127.0.0.1:4353";
const NMEA_PERIOD: f32 = 0.2;
const IGC_WRITE_PERIOD: f32 = 10.0;

struct IgcSink {
    writer: IgcWriter,
    dir: PathBuf,
    path: PathBuf,
    /// Temps de partie du dernier point enregistré (s).
    last_fix: f64,
    since_write: f32,
    dirty: bool,
}

#[derive(Resource)]
pub struct DataOut {
    nmea: Option<(UdpSocket, SocketAddr)>,
    anchor: GeoAnchor,
    date: (u32, u32, u32),
    nmea_acc: f32,
    igc: Option<IgcSink>,
}

/// Date et heure UTC réelles : (jour, mois, année sur deux chiffres, secondes depuis minuit).
fn utc_now() -> ((u32, u32, u32), u64) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    (fg_es::date_from_unix(secs), secs % 86_400)
}

impl DataOut {
    /// `nmea` : cible UDP (`ip:port`) ; `igc` : dossier des traces ; `origin_l93` : origine du relief réel, s'il y en a un.
    pub fn open(
        nmea: Option<&str>,
        igc: Option<&str>,
        origin_l93: Option<(f64, f64)>,
        site_monde: Option<(f64, f64)>,
    ) -> Option<Self> {
        let anchor = match origin_l93 {
            _ if site_monde.is_some() => {
                let (lat, lon) = site_monde.unwrap_or_default();
                GeoAnchor::monde(lat, lon)
            }
            Some((x, y)) => GeoAnchor::from_l93(x, y),
            None => {
                eprintln!(
                    "sorties de données : pas de relief réel, la position est fictive (origine posée sur Corbas)"
                );
                GeoAnchor::corbas()
            }
        };
        let nmea = nmea.and_then(|t| {
            let target = t.to_socket_addrs().ok().and_then(|mut a| a.next());
            let Some(target) = target else {
                eprintln!("sortie NMEA : adresse « {t} » illisible (attendu ip:port), désactivée");
                return None;
            };
            match UdpSocket::bind("0.0.0.0:0").and_then(|s| s.set_nonblocking(true).map(|()| s)) {
                Ok(s) => {
                    eprintln!("sortie NMEA : envoi UDP vers {target} (RMC, GGA, LXWP0 à 5 Hz)");
                    Some((s, target))
                }
                Err(e) => {
                    eprintln!("sortie NMEA : prise UDP impossible ({e}), désactivée");
                    None
                }
            }
        });
        let (date, day_secs) = utc_now();
        let igc = igc.map(|dir| {
            let dir = PathBuf::from(dir);
            let name = format!(
                "flight-glider-20{:02}{:02}{:02}-{:02}{:02}{:02}.igc",
                date.2,
                date.1,
                date.0,
                day_secs / 3600,
                day_secs / 60 % 60,
                day_secs % 60
            );
            eprintln!("trace IGC de simulation : {}", dir.join(&name).display());
            IgcSink {
                writer: IgcWriter::new(date, "Pilote simulateur", "Planeur provisoire", "SIM"),
                path: dir.join(name),
                dir,
                last_fix: f64::NEG_INFINITY,
                since_write: 0.0,
                dirty: false,
            }
        });
        if nmea.is_none() && igc.is_none() {
            return None;
        }
        Some(Self {
            nmea,
            anchor,
            date,
            nmea_acc: 0.0,
            igc,
        })
    }
}

/// Envoie les phrases NMEA et enrichit la trace IGC.
pub fn emit(clock: Res<Clock>, time: Res<Time>, out: Option<ResMut<DataOut>>) {
    let Some(mut out) = out else { return };
    let s = &clock.cur;
    let sigma =
        fg_sim::fg_base::geo::isa::density(s.pos.z.max(0.0)) / fg_sim::fg_base::geo::isa::RHO0;
    let sample = FeedSample {
        time_s: s.time,
        x: s.pos.x,
        y: s.pos.y,
        alt_m: s.pos.z,
        vx: s.vel.x,
        vy: s.vel.y,
        vario: s.vario,
        ias_ms: s.airspeed * sigma.sqrt(),
        heading_deg: (90.0 - s.heading.to_degrees()).rem_euclid(360.0),
    };
    let dt = time.delta_secs().min(0.25);

    out.nmea_acc += dt;
    if out.nmea_acc >= NMEA_PERIOD && !clock.paused {
        out.nmea_acc = 0.0;
        if let Some((socket, target)) = &out.nmea {
            for sentence in fg_es::feed_sentences(&out.anchor, &sample, out.date) {
                // Un échec d'envoi (personne n'écoute) n'est pas une erreur : XCSoar peut démarrer plus tard.
                let _ = socket.send_to(sentence.as_bytes(), target);
            }
        }
    }

    let anchor = out.anchor;
    if let Some(igc) = &mut out.igc {
        // Retour en arrière du temps (recommencer avec R) : on repart d'une nouvelle trace dans le même fichier.
        if s.time < igc.last_fix {
            igc.last_fix = f64::NEG_INFINITY;
        }
        if s.time - igc.last_fix >= 1.0 && !clock.paused {
            igc.last_fix = s.time;
            igc.writer.push(fg_es::feed_fix(&anchor, &sample));
            igc.dirty = true;
        }
        igc.since_write += dt;
        if igc.dirty && igc.since_write >= IGC_WRITE_PERIOD {
            igc.since_write = 0.0;
            igc.dirty = false;
            let text = igc.writer.render();
            if std::fs::create_dir_all(&igc.dir)
                .and_then(|()| std::fs::write(&igc.path, text))
                .is_err()
            {
                eprintln!("trace IGC : écriture impossible dans {}", igc.dir.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_cible_nmea_se_lit_et_une_adresse_fausse_desactive_la_sortie() {
        assert!(DataOut::open(Some("pas une adresse"), None, None, None).is_none());
        let o = DataOut::open(
            Some("127.0.0.1:4353"),
            None,
            Some((842_000.0, 6_518_000.0)),
            None,
        );
        assert!(o.is_some());
        // Rien demandé : pas de sortie.
        assert!(DataOut::open(None, None, None, None).is_none());
    }

    #[test]
    fn les_phrases_arrivent_en_udp_sur_la_boucle_locale() {
        // Un « XCSoar » écoute, la sortie envoie : les trois phrases arrivent bien formées.
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let port = rx.local_addr().unwrap().port();
        let out = DataOut::open(
            Some(&format!("127.0.0.1:{port}")),
            None,
            Some((842_000.0, 6_518_000.0)),
            None,
        )
        .unwrap();
        let (socket, target) = out.nmea.as_ref().unwrap();
        let sample = FeedSample {
            time_s: 43_200.0,
            x: 100.0,
            y: 200.0,
            alt_m: 900.0,
            vx: 10.0,
            vy: 20.0,
            vario: -0.5,
            ias_ms: 30.0,
            heading_deg: 27.0,
        };
        for s in fg_es::feed_sentences(&out.anchor, &sample, out.date) {
            socket.send_to(s.as_bytes(), target).unwrap();
        }
        let mut buf = [0u8; 256];
        let mut got = Vec::new();
        for _ in 0..3 {
            let (n, _) = rx.recv_from(&mut buf).unwrap();
            got.push(String::from_utf8_lossy(&buf[..n]).to_string());
        }
        assert!(got[0].starts_with("$GPRMC,120000.00,A,"), "{}", got[0]);
        assert!(got[1].starts_with("$GPGGA,120000.00,"), "{}", got[1]);
        assert!(
            got[2].starts_with("$LXWP0,N,108.0,900.0,-0.50,"),
            "{}",
            got[2]
        );
    }
}
