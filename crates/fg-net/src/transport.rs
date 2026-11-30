//! Transport de datagrammes : un trait minimal, son implémentation sur `std::net::UdpSocket` non bloquant, et (dans
//! [`crate::degraded`]) une enveloppe de test qui dégrade le réseau.
//!
//! Le temps (`now_us`) est passé à chaque appel : l'enveloppe de test s'en sert pour libérer les paquets retardés
//! sur une horloge virtuelle, sans jamais dormir.

use std::io;
use std::net::{SocketAddr, UdpSocket};

use crate::protocol::MAX_PACKET;

pub trait Transport {
    /// Adresse locale (utile pour connaître le port éphémère attribué).
    fn local_addr(&self) -> io::Result<SocketAddr>;

    /// Envoie un datagramme. UDP ne garantit rien : une erreur ici n'est pas fatale pour la partie.
    fn send_to(&mut self, buf: &[u8], addr: SocketAddr, now_us: u64) -> io::Result<()>;

    /// Reçoit un datagramme s'il y en a un de prêt (`Ok(None)` sinon, jamais d'attente).
    fn recv_from(&mut self, buf: &mut [u8], now_us: u64)
    -> io::Result<Option<(usize, SocketAddr)>>;
}

/// `UdpSocket` non bloquant.
#[derive(Debug)]
pub struct UdpTransport {
    socket: UdpSocket,
}

impl UdpTransport {
    /// Ouvre un socket UDP sur `addr` (port 0 : port éphémère choisi par le système).
    pub fn bind(addr: impl std::net::ToSocketAddrs) -> io::Result<Self> {
        let socket = UdpSocket::bind(addr)?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket })
    }

    /// Socket de boucle locale sur un port éphémère (tests, parties à une seule machine).
    pub fn bind_loopback() -> io::Result<Self> {
        Self::bind("127.0.0.1:0")
    }

    pub fn socket(&self) -> &UdpSocket {
        &self.socket
    }
}

impl Transport for UdpTransport {
    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    fn send_to(&mut self, buf: &[u8], addr: SocketAddr, _now_us: u64) -> io::Result<()> {
        match self.socket.send_to(buf, addr) {
            Ok(_) => Ok(()),
            // Tampon d'envoi plein : le paquet est perdu, comme n'importe quel datagramme.
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(()),
            Err(e) => Err(e),
        }
    }

    fn recv_from(
        &mut self,
        buf: &mut [u8],
        _now_us: u64,
    ) -> io::Result<Option<(usize, SocketAddr)>> {
        // Un datagramme plus grand que le tampon serait tronqué en silence : on lit un octet de plus que le maximum
        // pour que le décodeur le voie « trop long ».
        debug_assert!(buf.len() > MAX_PACKET);
        // Sous Windows, un envoi vers un port fermé fait remonter `ConnectionReset` sur la lecture suivante : ce n'est
        // pas une erreur de ce socket, on passe au datagramme suivant (borné pour ne pas boucler indéfiniment).
        for _ in 0..64 {
            match self.socket.recv_from(buf) {
                Ok((n, from)) => return Ok(Some((n, from))),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionReset
                            | io::ErrorKind::ConnectionRefused
                            | io::ErrorKind::Interrupted
                    ) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }
}

/// Taille du tampon de réception à fournir à [`Transport::recv_from`] : un octet de plus que [`MAX_PACKET`].
pub const RECV_BUFFER: usize = MAX_PACKET + 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deux_sockets_de_boucle_locale_s_echangent_un_datagramme() {
        let mut a = UdpTransport::bind_loopback().unwrap();
        let mut b = UdpTransport::bind_loopback().unwrap();
        let mut buf = [0u8; RECV_BUFFER];
        assert!(b.recv_from(&mut buf, 0).unwrap().is_none());
        a.send_to(b"bonjour", b.local_addr().unwrap(), 0).unwrap();
        let mut recu = None;
        for _ in 0..2000 {
            if let Some(r) = b.recv_from(&mut buf, 0).unwrap() {
                recu = Some(r);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let (n, from) = recu.expect("datagramme reçu");
        assert_eq!(&buf[..n], b"bonjour");
        assert_eq!(from, a.local_addr().unwrap());
    }
}
