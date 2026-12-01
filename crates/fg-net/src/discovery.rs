//! Découverte des parties sur le réseau local : au lieu de taper `ip:port`, le client diffuse une requête UDP et les hôtes
//! répondent avec le port de jeu et un nom.
//!
//! Deux paquets, chacun terminé par un CRC-32 comme le protocole de jeu (`FGDQ` : requête, `FGDA` : annonce), sur un
//! **port de découverte** distinct du port de jeu ([`DISCOVERY_PORT`]). Le décodage refuse sans panique tout paquet
//! tronqué, corrompu, d'une autre version ou au nom invalide.
//!
//! **Ce qui n'est pas vérifié** : la diffusion sur un vrai réseau (routeurs, points d'accès qui isolent les clients, pare-feu
//! Windows). Les tests envoient en unicast en boucle locale ; la diffusion `255.255.255.255` n'a pas été essayée entre
//! deux machines.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use crate::crc::crc32;

/// Port UDP de la découverte (distinct du port de jeu).
pub const DISCOVERY_PORT: u16 = 4778;
/// Version du format de découverte.
pub const DISCOVERY_VERSION: u8 = 1;
/// Longueur maximale (octets UTF-8) du nom d'une partie.
pub const MAX_NAME: usize = 32;

const QUERY_MAGIC: [u8; 4] = *b"FGDQ";
const ANNOUNCE_MAGIC: [u8; 4] = *b"FGDA";

/// Ce qu'un hôte annonce.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Announcement {
    /// Port UDP du jeu (l'adresse IP est celle de l'expéditeur de l'annonce).
    pub game_port: u16,
    /// Nombre de joueurs déjà connectés.
    pub players: u8,
    /// Nom de la partie (au plus [`MAX_NAME`] octets, sans caractère de contrôle).
    pub name: String,
}

/// Défaut de décodage d'un paquet de découverte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscoveryError {
    TooShort,
    BadMagic,
    BadVersion,
    BadCrc,
    BadLength,
    BadName,
}

fn seal(mut body: Vec<u8>) -> Vec<u8> {
    let crc = crc32(&body);
    body.extend_from_slice(&crc.to_le_bytes());
    body
}

fn unseal(bytes: &[u8], magic: [u8; 4]) -> Result<&[u8], DiscoveryError> {
    if bytes.len() < 4 + 1 + 4 {
        return Err(DiscoveryError::TooShort);
    }
    let (body, tail) = bytes.split_at(bytes.len() - 4);
    if body[..4] != magic {
        return Err(DiscoveryError::BadMagic);
    }
    let crc = u32::from_le_bytes([tail[0], tail[1], tail[2], tail[3]]);
    if crc != crc32(body) {
        return Err(DiscoveryError::BadCrc);
    }
    if body[4] != DISCOVERY_VERSION {
        return Err(DiscoveryError::BadVersion);
    }
    Ok(&body[5..])
}

/// Paquet de requête.
pub fn encode_query() -> Vec<u8> {
    let mut b = QUERY_MAGIC.to_vec();
    b.push(DISCOVERY_VERSION);
    seal(b)
}

/// Vérifie qu'un paquet est une requête valide.
pub fn decode_query(bytes: &[u8]) -> Result<(), DiscoveryError> {
    let rest = unseal(bytes, QUERY_MAGIC)?;
    if rest.is_empty() {
        Ok(())
    } else {
        Err(DiscoveryError::BadLength)
    }
}

/// Paquet d'annonce. Le nom est débarrassé des caractères de contrôle puis tronqué à [`MAX_NAME`] octets sur une
/// frontière de caractère.
pub fn encode_announce(a: &Announcement) -> Vec<u8> {
    let mut name: String = a.name.chars().filter(|c| !c.is_control()).collect();
    while name.len() > MAX_NAME {
        name.pop();
    }
    let mut b = ANNOUNCE_MAGIC.to_vec();
    b.push(DISCOVERY_VERSION);
    b.extend_from_slice(&a.game_port.to_le_bytes());
    b.push(a.players);
    b.push(name.len() as u8);
    b.extend_from_slice(name.as_bytes());
    seal(b)
}

/// Décode une annonce.
pub fn decode_announce(bytes: &[u8]) -> Result<Announcement, DiscoveryError> {
    let rest = unseal(bytes, ANNOUNCE_MAGIC)?;
    if rest.len() < 4 {
        return Err(DiscoveryError::TooShort);
    }
    let game_port = u16::from_le_bytes([rest[0], rest[1]]);
    let players = rest[2];
    let len = usize::from(rest[3]);
    if len > MAX_NAME || rest.len() != 4 + len {
        return Err(DiscoveryError::BadLength);
    }
    let name = std::str::from_utf8(&rest[4..]).map_err(|_| DiscoveryError::BadName)?;
    if name.chars().any(char::is_control) {
        return Err(DiscoveryError::BadName);
    }
    Ok(Announcement {
        game_port,
        players,
        name: name.to_string(),
    })
}

/// Côté hôte : répond aux requêtes reçues sur le port de découverte. À appeler régulièrement (non bloquant).
pub struct Responder {
    socket: UdpSocket,
}

impl Responder {
    /// Écoute sur `addr` (en jeu : `0.0.0.0:`[`DISCOVERY_PORT`]).
    pub fn bind(addr: impl std::net::ToSocketAddrs) -> io::Result<Self> {
        let socket = UdpSocket::bind(addr)?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket })
    }

    /// Adresse locale (utile quand on a demandé le port 0).
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// Répond à toutes les requêtes en attente avec `announcement` ; renvoie le nombre de réponses envoyées. Les paquets
    /// invalides sont ignorés en silence.
    pub fn poll(&self, announcement: &Announcement) -> usize {
        let reply = encode_announce(announcement);
        let mut buf = [0u8; 64];
        let mut sent = 0;
        // Borne : une rafale de requêtes ne peut pas bloquer l'image.
        for _ in 0..16 {
            match self.socket.recv_from(&mut buf) {
                Ok((n, from)) => {
                    if decode_query(&buf[..n]).is_ok() && self.socket.send_to(&reply, from).is_ok()
                    {
                        sent += 1;
                    }
                }
                Err(_) => break,
            }
        }
        sent
    }
}

/// Côté client : envoie une requête à chaque cible et recueille les annonces pendant `wait`. L'adresse renvoyée est celle
/// de l'hôte (IP de l'expéditeur, port de jeu annoncé). Sans doublon, dans l'ordre d'arrivée.
pub fn scan(targets: &[SocketAddr], wait: Duration) -> io::Result<Vec<(SocketAddr, Announcement)>> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.set_broadcast(true)?;
    socket.set_read_timeout(Some(Duration::from_millis(50)))?;
    let query = encode_query();
    for t in targets {
        // Une cible injoignable (pas de réseau, interface absente) ne fait pas échouer la recherche.
        let _ = socket.send_to(&query, t);
    }
    let mut found: Vec<(SocketAddr, Announcement)> = Vec::new();
    let mut buf = [0u8; 128];
    let end = Instant::now() + wait;
    while Instant::now() < end {
        if let Ok((n, from)) = socket.recv_from(&mut buf)
            && let Ok(a) = decode_announce(&buf[..n])
        {
            let host = SocketAddr::new(from.ip(), a.game_port);
            if !found.iter().any(|(h, _)| *h == host) {
                found.push((host, a));
            }
        }
    }
    Ok(found)
}

/// Cible de diffusion par défaut : tout le réseau local, port de découverte.
pub fn broadcast_target() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::BROADCAST, DISCOVERY_PORT))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn annonce() -> Announcement {
        Announcement {
            game_port: 4777,
            players: 1,
            name: "Corbas — club".into(),
        }
    }

    #[test]
    fn la_requete_et_l_annonce_font_l_aller_retour() {
        assert_eq!(decode_query(&encode_query()), Ok(()));
        let a = annonce();
        assert_eq!(decode_announce(&encode_announce(&a)), Ok(a));
    }

    #[test]
    fn les_paquets_defectueux_sont_refuses_sans_panique() {
        let ok = encode_announce(&annonce());
        // Tronqué à toutes les longueurs.
        for n in 0..ok.len() {
            assert!(decode_announce(&ok[..n]).is_err(), "longueur {n}");
        }
        // Un octet corrompu, n'importe où.
        for i in 0..ok.len() {
            let mut b = ok.clone();
            b[i] ^= 0x5a;
            assert!(decode_announce(&b).is_err(), "octet {i}");
        }
        // Requête prise pour une annonce et inversement.
        assert_eq!(
            decode_announce(&encode_query()),
            Err(DiscoveryError::BadMagic)
        );
        assert_eq!(decode_query(&ok), Err(DiscoveryError::BadMagic));
        // Autre version (CRC recalculé : seule la version est fausse).
        let mut v = ANNOUNCE_MAGIC.to_vec();
        v.push(DISCOVERY_VERSION + 1);
        assert_eq!(decode_announce(&seal(v)), Err(DiscoveryError::BadVersion));
        // Octets en trop après le nom.
        let mut long = ANNOUNCE_MAGIC.to_vec();
        long.push(DISCOVERY_VERSION);
        long.extend_from_slice(&[0x69, 0x0f, 1, 1, b'a', b'b']);
        assert_eq!(decode_announce(&seal(long)), Err(DiscoveryError::BadLength));
    }

    #[test]
    fn le_nom_est_borne_nettoye_et_coupe_sur_une_frontiere_de_caractere() {
        let a = Announcement {
            game_port: 1,
            players: 0,
            name: format!("a\nb\t{}", "é".repeat(40)),
        };
        let back = decode_announce(&encode_announce(&a)).unwrap();
        assert!(back.name.len() <= MAX_NAME);
        assert!(back.name.starts_with("ab"));
        assert!(!back.name.chars().any(char::is_control));
        // Un nom non UTF-8 ou avec contrôle est refusé au décodage.
        let mut b = ANNOUNCE_MAGIC.to_vec();
        b.push(DISCOVERY_VERSION);
        b.extend_from_slice(&[1, 0, 0, 2, 0xff, 0xfe]);
        assert_eq!(decode_announce(&seal(b)), Err(DiscoveryError::BadName));
        let mut c = ANNOUNCE_MAGIC.to_vec();
        c.push(DISCOVERY_VERSION);
        c.extend_from_slice(&[1, 0, 0, 2, b'a', 0x07]);
        assert_eq!(decode_announce(&seal(c)), Err(DiscoveryError::BadName));
    }

    #[test]
    fn un_client_trouve_l_hote_en_boucle_locale() {
        let responder = Responder::bind("127.0.0.1:0").unwrap();
        let target = responder.local_addr().unwrap();
        let a = annonce();
        let t = std::thread::spawn({
            let a = a.clone();
            move || {
                let end = Instant::now() + Duration::from_millis(800);
                let mut sent = 0;
                while Instant::now() < end {
                    sent += responder.poll(&a);
                    std::thread::sleep(Duration::from_millis(5));
                }
                sent
            }
        });
        let found = scan(&[target], Duration::from_millis(400)).unwrap();
        assert_eq!(t.join().unwrap(), 1, "une requête, une réponse");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, SocketAddr::from(([127, 0, 0, 1], 4777)));
        assert_eq!(found[0].1, a);
    }

    #[test]
    fn l_hote_ignore_les_paquets_qui_ne_sont_pas_des_requetes() {
        let responder = Responder::bind("127.0.0.1:0").unwrap();
        let target = responder.local_addr().unwrap();
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        s.set_read_timeout(Some(Duration::from_millis(150)))
            .unwrap();
        s.send_to(b"n importe quoi", target).unwrap();
        s.send_to(&encode_announce(&annonce()), target).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(responder.poll(&annonce()), 0);
        let mut buf = [0u8; 64];
        assert!(s.recv_from(&mut buf).is_err(), "aucune réponse attendue");
    }

    #[test]
    fn sans_hote_la_recherche_rend_une_liste_valide_et_une_cible_morte_ne_plante_pas() {
        let found = scan(
            &[SocketAddr::from(([127, 0, 0, 1], 9)), broadcast_target()],
            Duration::from_millis(120),
        )
        .unwrap();
        // Rien n'écoute sur le port 9 ; la diffusion peut atteindre un hôte réel du réseau : on n'exige que la validité.
        assert!(found.iter().all(|(h, a)| h.port() == a.game_port));
    }
}
