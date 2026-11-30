//! Suivi de tête (OpenTrack, ou tout logiciel qui sait envoyer « UDP over network ») : le simulateur écoute un port UDP et
//! applique la pose de la tête au regard et à la position de l'œil en vue cockpit, en plus de la souris et du pavé numérique.
//!
//! Format du paquet OpenTrack « UDP over network » : 6 nombres `f64` petit-boutiste = X, Y, Z (centimètres) puis lacet,
//! tangage, roulis (degrés), soit 48 octets (source : documentation d'OpenTrack, **NON VÉRIFIÉ ici avec un vrai capteur**).
//! Les sens des axes dépendent du logiciel et du capteur : `config/suivi-tete.txt` donne un signe par axe (par défaut +1)
//! à inverser si la tête va du mauvais côté. Pavé numérique 5 : recentre aussi le suivi.
//!
//! Lancement : `--suivi-tete [port]` (4242 par défaut, port d'OpenTrack).

use std::net::UdpSocket;

use bevy::prelude::*;

pub const CONFIG_FILE: &str = "config/suivi-tete.txt";
pub const DEFAULT_PORT: u16 = 4242;
/// Taille d'un paquet : 6 × f64.
pub const PACKET_LEN: usize = 48;
/// Au-delà de ce délai sans paquet (s), la tête revient doucement au centre.
const LOST_AFTER: f32 = 1.0;
/// Amplitudes maximales du suivi (m ; degrés) : un capteur fou ne doit pas sortir la caméra du cockpit.
const MAX_OFFSET: Vec3 = Vec3::new(0.30, 0.25, 0.35);
const MAX_ANGLE: f32 = 180.0;

/// Réglages du suivi (`config/suivi-tete.txt`).
#[derive(Clone, Debug, PartialEq)]
pub struct TrackConfig {
    pub port: u16,
    /// Signes (+1 ou −1) : x droite, y haut, z arrière, lacet (droite), tangage (haut), roulis (penché à droite).
    pub signs: [f32; 6],
    /// Gain sur les angles (1 = la tête virtuelle suit exactement la vraie ; 2 = amplifie, utile avec un seul écran).
    pub angle_gain: f32,
    /// Constante de temps du lissage (s) ; 0 = aucun.
    pub smoothing: f32,
}

impl Default for TrackConfig {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            signs: [1.0; 6],
            angle_gain: 1.0,
            smoothing: 0.05,
        }
    }
}

impl TrackConfig {
    pub fn from_text(text: &str) -> Self {
        let mut c = Self::default();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim().replace(',', ".");
            let sign = |v: &str| match v.parse::<f32>() {
                Ok(x) if x < 0.0 => Some(-1.0),
                Ok(x) if x > 0.0 => Some(1.0),
                _ => None,
            };
            match k.trim() {
                "port" => {
                    if let Ok(p) = v.parse::<u16>()
                        && p > 0
                    {
                        c.port = p;
                    }
                }
                "signe-x" => c.signs[0] = sign(&v).unwrap_or(c.signs[0]),
                "signe-y" => c.signs[1] = sign(&v).unwrap_or(c.signs[1]),
                "signe-z" => c.signs[2] = sign(&v).unwrap_or(c.signs[2]),
                "signe-lacet" => c.signs[3] = sign(&v).unwrap_or(c.signs[3]),
                "signe-tangage" => c.signs[4] = sign(&v).unwrap_or(c.signs[4]),
                "signe-roulis" => c.signs[5] = sign(&v).unwrap_or(c.signs[5]),
                "gain-angles" => {
                    if let Ok(g) = v.parse::<f32>()
                        && g.is_finite()
                    {
                        c.angle_gain = g.clamp(0.1, 5.0);
                    }
                }
                "lissage" => {
                    if let Ok(s) = v.parse::<f32>()
                        && s.is_finite()
                    {
                        c.smoothing = s.clamp(0.0, 1.0);
                    }
                }
                _ => {}
            }
        }
        c
    }

    pub fn load() -> Self {
        std::fs::read_to_string(CONFIG_FILE)
            .map(|t| Self::from_text(&t))
            .unwrap_or_default()
    }
}

/// Décode un paquet OpenTrack : [x, y, z] en cm, [lacet, tangage, roulis] en degrés. `None` si trop court ou non fini.
pub fn parse_packet(buf: &[u8]) -> Option<[f64; 6]> {
    if buf.len() < PACKET_LEN {
        return None;
    }
    let mut v = [0.0f64; 6];
    for (i, chunk) in buf[..PACKET_LEN].chunks(8).enumerate() {
        v[i] = f64::from_le_bytes(chunk.try_into().ok()?);
        if !v[i].is_finite() {
            return None;
        }
    }
    Some(v)
}

/// Pose de la tête appliquée au cockpit : décalage de l'œil (m, repère du planeur : x droite, y haut, z arrière) et rotation
/// supplémentaire du regard (degrés). Tout à zéro tant qu'aucun suivi ne tourne.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Default)]
pub struct HeadTrack {
    pub offset: Vec3,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub roll_deg: f32,
    pub active: bool,
}

impl HeadTrack {
    /// Rotation du regard due au suivi, composée après celle de la souris.
    pub fn rotation(self) -> Quat {
        Quat::from_euler(
            EulerRot::YXZ,
            -self.yaw_deg.to_radians(),
            self.pitch_deg.to_radians(),
            -self.roll_deg.to_radians(),
        )
    }
}

/// Machine à états du suivi, sans dépendance à Bevy (testée seule).
#[derive(Debug)]
pub struct Tracker {
    cfg: TrackConfig,
    /// Dernier paquet brut reçu.
    raw: [f64; 6],
    /// Pose brute prise comme zéro (recentrage).
    reference: [f64; 6],
    /// Valeurs lissées : x, y, z (m), lacet, tangage, roulis (degrés).
    cur: [f32; 6],
    since_packet: f32,
    seen: bool,
}

impl Tracker {
    pub fn new(cfg: TrackConfig) -> Self {
        Self {
            cfg,
            raw: [0.0; 6],
            reference: [0.0; 6],
            cur: [0.0; 6],
            since_packet: f32::MAX,
            seen: false,
        }
    }

    /// Reçoit un paquet : le premier sert aussi de zéro (la tête est supposée au centre au lancement).
    pub fn ingest(&mut self, p: [f64; 6]) {
        if !self.seen {
            self.reference = p;
            self.seen = true;
        }
        self.raw = p;
        self.since_packet = 0.0;
    }

    /// Prend la pose actuelle comme zéro (touche 5 du pavé numérique).
    pub fn recenter(&mut self) {
        self.reference = self.raw;
    }

    /// Objectif non lissé : (décalage m, angles degrés) après signes, gain et bornes.
    fn target(&self) -> [f32; 6] {
        let d = |i: usize| (self.raw[i] - self.reference[i]) as f32;
        let s = &self.cfg.signs;
        let g = self.cfg.angle_gain;
        let lost = self.since_packet > LOST_AFTER;
        if lost || !self.seen {
            return [0.0; 6];
        }
        [
            (s[0] * d(0) / 100.0).clamp(-MAX_OFFSET.x, MAX_OFFSET.x),
            (s[1] * d(1) / 100.0).clamp(-MAX_OFFSET.y, MAX_OFFSET.y),
            (s[2] * d(2) / 100.0).clamp(-MAX_OFFSET.z, MAX_OFFSET.z),
            (s[3] * g * d(3)).clamp(-MAX_ANGLE, MAX_ANGLE),
            (s[4] * g * d(4)).clamp(-MAX_ANGLE, MAX_ANGLE),
            (s[5] * d(5)).clamp(-MAX_ANGLE, MAX_ANGLE),
        ]
    }

    /// Avance de `dt` secondes et renvoie la pose lissée. Sans paquet depuis `LOST_AFTER` s, revient au centre.
    pub fn update(&mut self, dt: f32) -> HeadTrack {
        self.since_packet = (self.since_packet + dt).min(1.0e6);
        let target = self.target();
        // Le retour au centre après perte est plus lent que le suivi (pas de saccade).
        let tau = if self.since_packet > LOST_AFTER {
            0.6
        } else {
            self.cfg.smoothing
        };
        let k = if tau <= 1e-4 {
            1.0
        } else {
            1.0 - (-dt / tau).exp()
        };
        for (c, t) in self.cur.iter_mut().zip(target) {
            *c += (t - *c) * k;
        }
        HeadTrack {
            offset: Vec3::new(self.cur[0], self.cur[1], self.cur[2]),
            yaw_deg: self.cur[3],
            pitch_deg: self.cur[4],
            roll_deg: self.cur[5],
            active: self.seen && self.since_packet <= LOST_AFTER,
        }
    }
}

/// Prise UDP non bloquante et état du suivi.
#[derive(Resource)]
pub struct TrackInput {
    socket: UdpSocket,
    tracker: Tracker,
}

impl TrackInput {
    /// Ouvre le port d'écoute ; `None` (avec un message) si le port est pris.
    pub fn open(port: Option<u16>) -> Option<Self> {
        let cfg = TrackConfig::load();
        let port = port.unwrap_or(cfg.port);
        match UdpSocket::bind(("0.0.0.0", port)).and_then(|s| s.set_nonblocking(true).map(|()| s)) {
            Ok(socket) => {
                eprintln!("suivi de tête : écoute du port UDP {port} (format OpenTrack)");
                Some(Self {
                    socket,
                    tracker: Tracker::new(cfg),
                })
            }
            Err(e) => {
                eprintln!("suivi de tête : port UDP {port} indisponible ({e}), suivi désactivé");
                None
            }
        }
    }
}

/// Lit les paquets en attente (le dernier compte), recentre sur Pavé 5, met à jour la pose de la tête.
pub fn poll(
    input: Option<ResMut<TrackInput>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut track: ResMut<HeadTrack>,
) {
    let Some(mut input) = input else { return };
    let mut buf = [0u8; 256];
    while let Ok((n, _)) = input.socket.recv_from(&mut buf) {
        if let Some(p) = parse_packet(&buf[..n]) {
            input.tracker.ingest(p);
        }
    }
    if keys.just_pressed(KeyCode::Numpad5) {
        input.tracker.recenter();
    }
    let new = input.tracker.update(time.delta_secs().min(0.1));
    if *track != new {
        *track = new;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(v: [f64; 6]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    #[test]
    fn le_paquet_opentrack_est_decode_et_les_paquets_faux_sont_refuses() {
        let p = parse_packet(&packet([1.0, -2.0, 3.5, 30.0, -10.0, 5.0])).unwrap();
        assert_eq!(p, [1.0, -2.0, 3.5, 30.0, -10.0, 5.0]);
        // Trop court, ou valeur non finie : refusé.
        assert!(parse_packet(&packet([0.0; 6])[..47]).is_none());
        assert!(parse_packet(&packet([f64::NAN, 0.0, 0.0, 0.0, 0.0, 0.0])).is_none());
        assert!(parse_packet(&packet([0.0, f64::INFINITY, 0.0, 0.0, 0.0, 0.0])).is_none());
        // Plus long (paquets avec en-tête de numéro) : les 48 premiers octets comptent.
        let mut long = packet([0.0, 0.0, 0.0, 12.0, 0.0, 0.0]);
        long.extend([0u8; 8]);
        assert_eq!(parse_packet(&long).unwrap()[3], 12.0);
    }

    #[test]
    fn la_tete_suit_apres_lissage_avec_signes_gain_et_bornes() {
        let cfg = TrackConfig {
            smoothing: 0.0,
            ..TrackConfig::default()
        };
        let mut t = Tracker::new(cfg);
        // Premier paquet = zéro : aucune pose.
        t.ingest([5.0, 5.0, 5.0, 10.0, 10.0, 10.0]);
        let h = t.update(0.016);
        assert_eq!(h.offset, Vec3::ZERO);
        assert!(h.active);
        // Tête à droite de 10 cm, tournée de 30° : x = +0,10 m, lacet = +30°.
        t.ingest([15.0, 5.0, 5.0, 40.0, 10.0, 10.0]);
        let h = t.update(0.016);
        assert!((h.offset.x - 0.10).abs() < 1e-6 && (h.yaw_deg - 30.0).abs() < 1e-4);
        // Bornes : 2 m de translation sont ramenés à la limite du cockpit.
        t.ingest([205.0, 5.0, 5.0, 10.0, 10.0, 10.0]);
        assert!((t.update(0.016).offset.x - MAX_OFFSET.x).abs() < 1e-6);
        // Signes et gain.
        let cfg = TrackConfig {
            signs: [-1.0, 1.0, 1.0, -1.0, 1.0, 1.0],
            angle_gain: 2.0,
            smoothing: 0.0,
            ..TrackConfig::default()
        };
        let mut t = Tracker::new(cfg);
        t.ingest([0.0; 6]);
        t.ingest([10.0, 0.0, 0.0, 20.0, 0.0, 0.0]);
        let h = t.update(0.016);
        assert!((h.offset.x + 0.10).abs() < 1e-6 && (h.yaw_deg + 40.0).abs() < 1e-4);
    }

    #[test]
    fn le_recentrage_et_la_perte_du_signal_ramenent_la_tete_au_centre() {
        let mut t = Tracker::new(TrackConfig {
            smoothing: 0.0,
            ..TrackConfig::default()
        });
        t.ingest([0.0; 6]);
        t.ingest([0.0, 0.0, 0.0, 25.0, 0.0, 0.0]);
        assert!((t.update(0.016).yaw_deg - 25.0).abs() < 1e-4);
        // Touche 5 : la pose actuelle devient le zéro.
        t.recenter();
        assert!(t.update(0.016).yaw_deg.abs() < 1e-4);
        // Perte du signal : après 1 s sans paquet la tête repart vers le centre (retour lissé, 0,6 s).
        t.ingest([0.0, 0.0, 0.0, 50.0, 0.0, 0.0]); // +25° par rapport au nouveau zéro
        assert!((t.update(0.016).yaw_deg - 25.0).abs() < 1e-3);
        let mut last = 25.0;
        for _ in 0..400 {
            let h = t.update(0.016);
            assert!(h.yaw_deg <= last + 1e-4);
            last = h.yaw_deg;
        }
        assert!(last.abs() < 0.5, "{last}");
        assert!(!t.update(0.016).active);
    }

    #[test]
    fn le_lissage_converge_sans_depasser() {
        let mut t = Tracker::new(TrackConfig {
            smoothing: 0.1,
            ..TrackConfig::default()
        });
        t.ingest([0.0; 6]);
        t.ingest([0.0, 0.0, 0.0, 40.0, 0.0, 0.0]);
        let mut prev = 0.0;
        for _ in 0..200 {
            t.ingest([0.0, 0.0, 0.0, 40.0, 0.0, 0.0]);
            let y = t.update(0.016).yaw_deg;
            assert!(y >= prev && y <= 40.0 + 1e-4);
            prev = y;
        }
        assert!((prev - 40.0).abs() < 0.5);
    }

    #[test]
    fn la_configuration_se_lit_et_les_valeurs_folles_sont_ignorees() {
        let c = TrackConfig::from_text(
            "port=5000\nsigne-lacet=-1\nsigne-x=0\nsigne-tangage=abc\ngain-angles=2,5\nlissage=-3\n# commentaire\nz=1",
        );
        assert_eq!(c.port, 5000);
        assert_eq!(c.signs, [1.0, 1.0, 1.0, -1.0, 1.0, 1.0]);
        assert_eq!(c.angle_gain, 2.5);
        assert_eq!(c.smoothing, 0.0);
        assert_eq!(
            TrackConfig::from_text("port=0\ngain-angles=inf"),
            TrackConfig::default()
        );
    }

    #[test]
    fn un_vrai_paquet_udp_arrive_dans_la_prise() {
        // Bout en bout sur la boucle locale : un « OpenTrack » envoie, la prise non bloquante reçoit.
        let rx = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        rx.set_nonblocking(true).unwrap();
        let port = rx.local_addr().unwrap().port();
        let tx = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        tx.send_to(
            &packet([0.0, 0.0, 0.0, 15.0, 0.0, 0.0]),
            ("127.0.0.1", port),
        )
        .unwrap();
        let mut buf = [0u8; 256];
        let mut got = None;
        for _ in 0..200 {
            if let Ok((n, _)) = rx.recv_from(&mut buf) {
                got = parse_packet(&buf[..n]);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(got.unwrap()[3], 15.0);
    }

    #[test]
    fn la_rotation_du_suivi_tourne_du_bon_cote() {
        let h = HeadTrack {
            yaw_deg: 90.0,
            ..HeadTrack::default()
        };
        // Lacet positif = vers la droite (+X), comme pour la souris.
        assert!((h.rotation() * Vec3::NEG_Z - Vec3::X).length() < 1e-4);
        let h = HeadTrack {
            pitch_deg: 90.0,
            ..HeadTrack::default()
        };
        assert!((h.rotation() * Vec3::NEG_Z - Vec3::Y).length() < 1e-4);
        assert!((HeadTrack::default().rotation() * Vec3::NEG_Z - Vec3::NEG_Z).length() < 1e-5);
    }
}
