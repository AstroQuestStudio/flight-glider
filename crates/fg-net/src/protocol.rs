//! Protocole binaire (petit-boutiste, entiers et flottants écrits un à un, aucune représentation mémoire copiée).
//!
//! Paquet = en-tête de 24 octets + charge utile + CRC-32 (4 octets, calculé sur tout ce qui précède) :
//!
//! | octets | champ |
//! |---|---|
//! | 0..4 | magie `FGNT` |
//! | 4 | version du protocole ([`VERSION`]) |
//! | 5 | type de message |
//! | 6..8 | longueur de la charge utile (u16) |
//! | 8..12 | identifiant de session (u32, 0 avant d'en avoir reçu un) |
//! | 12..16 | numéro de séquence de l'émetteur (u32, un compteur par sens et par client) |
//! | 16..24 | horloge de simulation de l'émetteur, en pas de 240 Hz (u64) |
//!
//! Un paquet fait au plus [`MAX_PACKET`] octets (sous la MTU d'Ethernet, pas de fragmentation IP).
//!
//! Le décodage ne panique jamais : tout paquet trop court, tronqué, trop long, de mauvaise magie, d'une autre
//! version, au CRC faux, de type inconnu ou aux valeurs absurdes (flottant non fini, rôle inconnu, nombre d'éléments hors
//! borne, octets en trop) est refusé avec une [`DecodeError`].

use std::fmt;

use crate::crc::crc32;

pub const MAGIC: [u8; 4] = *b"FGNT";
/// Version du protocole : tout changement de format l'incrémente (aucune compatibilité arrière : LAN, même version
/// du jeu des deux côtés).
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 24;
pub const CRC_LEN: usize = 4;
/// Taille du plus petit paquet valide (en-tête + CRC, charge utile vide).
pub const MIN_PACKET: usize = HEADER_LEN + CRC_LEN;
/// Taille maximale d'un paquet (octets).
pub const MAX_PACKET: usize = 1200;
/// Nombre de commandes redondantes par paquet `Input`.
pub const MAX_INPUTS: usize = 4;
/// Nombre maximal d'aéronefs dans un `State`.
pub const MAX_AIRCRAFT: usize = 4;
/// Nombre de commandes sérialisées dans [`NetControls`].
pub const CONTROL_COUNT: usize = 14;

/// Rôle d'un joueur : remorqueur, planeur, ou simple observateur (ADR 0006 §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Tug = 1,
    Glider = 2,
    Observer = 3,
}

impl Role {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Tug),
            2 => Some(Self::Glider),
            3 => Some(Self::Observer),
            _ => None,
        }
    }

    /// Vrai si le rôle pilote un aéronef (donc unique dans une partie et autorisé à envoyer des `Input`).
    pub fn is_pilot(self) -> bool {
        self != Self::Observer
    }
}

/// Motif de refus d'un `Hello`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefuseReason {
    /// Le rôle demandé est déjà tenu (par un autre client ou par le joueur de l'hôte).
    RoleTaken = 1,
    /// L'hôte parle une autre version du protocole.
    UnsupportedVersion = 2,
    /// Plus de place pour des observateurs.
    HostFull = 3,
}

impl RefuseReason {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::RoleTaken),
            2 => Some(Self::UnsupportedVersion),
            3 => Some(Self::HostFull),
            _ => None,
        }
    }
}

/// Motif d'un `Bye`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByeReason {
    /// Départ volontaire.
    Normal = 0,
    /// L'hôte s'arrête.
    HostStopped = 1,
    /// L'hôte ne connaît pas cette session (redémarré, ou délai dépassé) : le client doit se reconnecter.
    UnknownSession = 2,
}

impl ByeReason {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Normal),
            1 => Some(Self::HostStopped),
            2 => Some(Self::UnknownSession),
            _ => None,
        }
    }
}

/// Commandes d'un joueur, sérialisées explicitement. Mêmes champs, mêmes unités et mêmes valeurs par défaut que
/// `fg_vol::Controls` (en `f32` : des valeurs normalisées entre −1 et 1 n'ont pas besoin de plus).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetControls {
    pub roll: f32,
    pub pitch: f32,
    pub airbrake: f32,
    pub rudder: f32,
    pub release: f32,
    pub mast: f32,
    pub ignition: f32,
    pub throttle: f32,
    pub flap: f32,
    pub gear: f32,
    pub dump_water: f32,
    pub tug_turn: f32,
    pub tug_throttle: f32,
    pub tug_pitch: f32,
}

impl Default for NetControls {
    fn default() -> Self {
        Self {
            roll: 0.0,
            pitch: 0.0,
            airbrake: 0.0,
            rudder: 0.0,
            release: 0.0,
            mast: 0.0,
            ignition: 0.0,
            throttle: 0.0,
            flap: 0.0,
            gear: 1.0,
            dump_water: 0.0,
            tug_turn: 0.0,
            tug_throttle: 1.0,
            tug_pitch: 0.0,
        }
    }
}

impl NetControls {
    /// Les commandes dans l'ordre de sérialisation.
    pub fn to_array(&self) -> [f32; CONTROL_COUNT] {
        [
            self.roll,
            self.pitch,
            self.airbrake,
            self.rudder,
            self.release,
            self.mast,
            self.ignition,
            self.throttle,
            self.flap,
            self.gear,
            self.dump_water,
            self.tug_turn,
            self.tug_throttle,
            self.tug_pitch,
        ]
    }

    pub fn from_array(a: [f32; CONTROL_COUNT]) -> Self {
        Self {
            roll: a[0],
            pitch: a[1],
            airbrake: a[2],
            rudder: a[3],
            release: a[4],
            mast: a[5],
            ignition: a[6],
            throttle: a[7],
            flap: a[8],
            gear: a[9],
            dump_water: a[10],
            tug_turn: a[11],
            tug_throttle: a[12],
            tug_pitch: a[13],
        }
    }

    fn is_finite(&self) -> bool {
        self.to_array().iter().all(|v| v.is_finite())
    }

    /// Interpolation linéaire commande par commande.
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let (a, b) = (self.to_array(), other.to_array());
        let mut o = [0.0f32; CONTROL_COUNT];
        for i in 0..CONTROL_COUNT {
            o[i] = a[i] + (b[i] - a[i]) * t;
        }
        Self::from_array(o)
    }
}

/// État du câble de remorquage tel que l'hôte le calcule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CableStatus {
    /// Pas de câble (vol libre).
    Absent = 0,
    /// Câble attaché, mou.
    Slack = 1,
    /// Câble attaché, tendu.
    Taut = 2,
    /// Largué (le câble pend ou est tombé).
    Released = 3,
    /// Rompu (faible maillon).
    Broken = 4,
}

impl CableStatus {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Absent),
            1 => Some(Self::Slack),
            2 => Some(Self::Taut),
            3 => Some(Self::Released),
            4 => Some(Self::Broken),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CableState {
    pub status: CableStatus,
    /// Tension (N), 0 si le câble n'est pas tendu.
    pub tension_n: f32,
}

impl Default for CableState {
    fn default() -> Self {
        Self {
            status: CableStatus::Absent,
            tension_n: 0.0,
        }
    }
}

/// État d'un aéronef : position en `f64` (le monde fait des dizaines de kilomètres), le reste en `f32`.
/// Les commandes sont quantifiées sur 16 bits dans le paquet (erreur ≤ 1/32 767) : elles ne servent qu'à l'affichage
/// (gouvernes, manettes), le calcul de vol reste chez l'hôte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AircraftState {
    /// Propriétaire de l'aéronef : [`Role::Tug`] ou [`Role::Glider`] (jamais `Observer`).
    pub role: Role,
    /// Position (m), repère du monde : x est, y nord, z haut.
    pub pos: [f64; 3],
    /// Vitesse (m/s), même repère.
    pub vel: [f32; 3],
    /// Attitude en quaternion (x, y, z, w), corps vers monde. Unitaire à la tolérance de [`QUAT_TOLERANCE`] près.
    pub quat: [f32; 4],
    pub controls: NetControls,
}

/// Écart toléré de la norme du quaternion reçu à 1 (un quaternion hors de cette plage est refusé).
pub const QUAT_TOLERANCE: f32 = 0.1;

/// Instantané autoritaire de l'hôte.
#[derive(Clone, Debug, PartialEq)]
pub struct NetState {
    /// Pas de simulation de l'instantané (240 Hz). Écrit dans l'en-tête du paquet.
    pub tick: u64,
    /// Dernier pas de commandes du destinataire que l'hôte a pris en compte (0 si aucun).
    pub acked_input_tick: u64,
    pub aircraft: Vec<AircraftState>,
    pub cable: CableState,
}

impl NetState {
    pub fn aircraft(&self, role: Role) -> Option<&AircraftState> {
        self.aircraft.iter().find(|a| a.role == role)
    }
}

/// Demande de connexion d'un client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hello {
    pub role: Role,
    /// Nombre choisi par le client : un `Welcome` qui ne le renvoie pas n'est pas la réponse à cette demande.
    pub nonce: u32,
}

/// Réponse de l'hôte : rôle attribué (avec l'identifiant de session dans l'en-tête) ou refus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Welcome {
    pub nonce: u32,
    pub result: Result<Role, RefuseReason>,
    /// Cadence d'envoi des `State` annoncée par l'hôte (Hz).
    pub state_hz: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputEntry {
    /// Pas de simulation auquel ces commandes s'appliquent.
    pub tick: u64,
    pub controls: NetControls,
}

/// Commandes d'un client : les (au plus 4) plus récentes, de la plus ancienne à la plus récente, pas strictement
/// croissants.
#[derive(Clone, Debug, PartialEq)]
pub struct InputMsg {
    /// Dernier pas d'instantané reçu de l'hôte par ce client.
    pub last_known_tick: u64,
    pub entries: Vec<InputEntry>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Hello(Hello),
    Welcome(Welcome),
    Input(InputMsg),
    State(NetState),
    Ping(u64),
    Pong(u64),
    Bye(ByeReason),
}

impl Message {
    fn kind(&self) -> u8 {
        match self {
            Self::Hello(_) => 1,
            Self::Welcome(_) => 2,
            Self::Input(_) => 3,
            Self::State(_) => 4,
            Self::Ping(_) => 5,
            Self::Pong(_) => 6,
            Self::Bye(_) => 7,
        }
    }
}

/// Champs d'en-tête que l'émetteur choisit (la magie, la version, le type et la longueur sont déduits).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Header {
    pub session: u32,
    pub seq: u32,
    /// Horloge de simulation de l'émetteur (pas de 240 Hz). Pour un `State`, c'est le pas de l'instantané.
    pub tick: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    pub header: Header,
    pub message: Message,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// Moins que l'en-tête et le CRC.
    TooShort,
    /// La longueur annoncée dépasse ce qui a été reçu.
    Truncated,
    /// Plus long que [`MAX_PACKET`], ou octets en trop après la charge utile annoncée.
    TooLong,
    BadMagic,
    /// Autre version du protocole (la version lue est donnée).
    UnsupportedVersion(u8),
    BadCrc,
    UnknownKind(u8),
    /// La charge utile ne correspond pas à la structure du message (trop courte ou trop longue).
    BadLength,
    /// Valeur hors domaine (rôle, motif, nombre d'éléments, ordre des pas…).
    BadValue(&'static str),
    /// Flottant NaN ou infini.
    NonFinite,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort => write!(f, "paquet trop court"),
            Self::Truncated => write!(f, "paquet tronqué"),
            Self::TooLong => write!(f, "paquet trop long"),
            Self::BadMagic => write!(f, "magie inconnue"),
            Self::UnsupportedVersion(v) => write!(f, "version {v} non prise en charge"),
            Self::BadCrc => write!(f, "CRC faux"),
            Self::UnknownKind(k) => write!(f, "type de message {k} inconnu"),
            Self::BadLength => write!(f, "charge utile de longueur inattendue"),
            Self::BadValue(what) => write!(f, "valeur hors domaine : {what}"),
            Self::NonFinite => write!(f, "flottant non fini"),
        }
    }
}

impl std::error::Error for DecodeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// Trop d'éléments (commandes, aéronefs) ou paquet plus long que [`MAX_PACKET`].
    TooLarge,
    /// Message que le décodeur refuserait (flottant non fini, rôle d'aéronef `Observer`, pas non croissants…).
    Invalid(&'static str),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "message trop grand"),
            Self::Invalid(what) => write!(f, "message invalide : {what}"),
        }
    }
}

impl std::error::Error for EncodeError {}

// ---------------------------------------------------------------------------------------------------------------
// Écriture
// ---------------------------------------------------------------------------------------------------------------

fn put_q16(o: &mut Vec<u8>, v: f32) {
    let q = (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
    o.extend_from_slice(&q.to_le_bytes());
}

fn put_controls_f32(o: &mut Vec<u8>, c: &NetControls) {
    for v in c.to_array() {
        o.extend_from_slice(&v.to_le_bytes());
    }
}

fn put_controls_q16(o: &mut Vec<u8>, c: &NetControls) {
    for v in c.to_array() {
        put_q16(o, v);
    }
}

fn payload_of(msg: &Message) -> Result<Vec<u8>, EncodeError> {
    let mut o = Vec::with_capacity(64);
    match msg {
        Message::Hello(h) => {
            o.push(h.role as u8);
            o.extend_from_slice(&h.nonce.to_le_bytes());
        }
        Message::Welcome(w) => {
            o.extend_from_slice(&w.nonce.to_le_bytes());
            match w.result {
                Ok(role) => {
                    o.push(0);
                    o.push(role as u8);
                }
                Err(reason) => {
                    o.push(reason as u8);
                    o.push(0);
                }
            }
            o.extend_from_slice(&w.state_hz.to_le_bytes());
        }
        Message::Input(i) => {
            if i.entries.is_empty() {
                return Err(EncodeError::Invalid("aucune commande"));
            }
            if i.entries.len() > MAX_INPUTS {
                return Err(EncodeError::TooLarge);
            }
            if i.entries.windows(2).any(|w| w[0].tick >= w[1].tick) {
                return Err(EncodeError::Invalid("pas de commandes non croissants"));
            }
            if i.entries.iter().any(|e| !e.controls.is_finite()) {
                return Err(EncodeError::Invalid("commande non finie"));
            }
            o.extend_from_slice(&i.last_known_tick.to_le_bytes());
            o.push(i.entries.len() as u8);
            for e in &i.entries {
                o.extend_from_slice(&e.tick.to_le_bytes());
                put_controls_f32(&mut o, &e.controls);
            }
        }
        Message::State(s) => {
            if s.aircraft.len() > MAX_AIRCRAFT {
                return Err(EncodeError::TooLarge);
            }
            if !s.cable.tension_n.is_finite() {
                return Err(EncodeError::Invalid("tension non finie"));
            }
            o.extend_from_slice(&s.acked_input_tick.to_le_bytes());
            o.push(s.cable.status as u8);
            o.extend_from_slice(&s.cable.tension_n.to_le_bytes());
            o.push(s.aircraft.len() as u8);
            for a in &s.aircraft {
                if !a.role.is_pilot() {
                    return Err(EncodeError::Invalid("aéronef d'un observateur"));
                }
                let finite = a.pos.iter().all(|v| v.is_finite())
                    && a.vel.iter().all(|v| v.is_finite())
                    && a.quat.iter().all(|v| v.is_finite())
                    && a.controls.is_finite();
                if !finite {
                    return Err(EncodeError::Invalid("valeur non finie"));
                }
                if !quat_ok(&a.quat) {
                    return Err(EncodeError::Invalid("quaternion non unitaire"));
                }
                o.push(a.role as u8);
                for v in a.pos {
                    o.extend_from_slice(&v.to_le_bytes());
                }
                for v in a.vel {
                    o.extend_from_slice(&v.to_le_bytes());
                }
                for v in a.quat {
                    o.extend_from_slice(&v.to_le_bytes());
                }
                put_controls_q16(&mut o, &a.controls);
            }
        }
        Message::Ping(t) | Message::Pong(t) => o.extend_from_slice(&t.to_le_bytes()),
        Message::Bye(r) => o.push(*r as u8),
    }
    Ok(o)
}

fn quat_ok(q: &[f32; 4]) -> bool {
    let n2: f32 = q.iter().map(|v| v * v).sum();
    n2.is_finite() && (n2.sqrt() - 1.0).abs() <= QUAT_TOLERANCE
}

/// Encode un message. L'horloge d'un `State` est celle de l'instantané (`state.tick`), pas `header.tick`.
pub fn encode(header: &Header, msg: &Message) -> Result<Vec<u8>, EncodeError> {
    let payload = payload_of(msg)?;
    let total = HEADER_LEN + payload.len() + CRC_LEN;
    if total > MAX_PACKET {
        return Err(EncodeError::TooLarge);
    }
    let tick = match msg {
        Message::State(s) => s.tick,
        _ => header.tick,
    };
    let mut o = Vec::with_capacity(total);
    o.extend_from_slice(&MAGIC);
    o.push(VERSION);
    o.push(msg.kind());
    o.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    o.extend_from_slice(&header.session.to_le_bytes());
    o.extend_from_slice(&header.seq.to_le_bytes());
    o.extend_from_slice(&tick.to_le_bytes());
    o.extend_from_slice(&payload);
    let crc = crc32(&o);
    o.extend_from_slice(&crc.to_le_bytes());
    Ok(o)
}

// ---------------------------------------------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------------------------------------------

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.p.checked_add(n).ok_or(DecodeError::BadLength)?;
        let s = self.b.get(self.p..end).ok_or(DecodeError::BadLength)?;
        self.p = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn i16(&mut self) -> Result<i16, DecodeError> {
        let s = self.take(2)?;
        Ok(i16::from_le_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn u64(&mut self) -> Result<u64, DecodeError> {
        let s = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(s);
        Ok(u64::from_le_bytes(a))
    }
    fn f32(&mut self) -> Result<f32, DecodeError> {
        let v = f32::from_bits(self.u32()?);
        if v.is_finite() {
            Ok(v)
        } else {
            Err(DecodeError::NonFinite)
        }
    }
    fn f64(&mut self) -> Result<f64, DecodeError> {
        let v = f64::from_bits(self.u64()?);
        if v.is_finite() {
            Ok(v)
        } else {
            Err(DecodeError::NonFinite)
        }
    }
    fn controls_f32(&mut self) -> Result<NetControls, DecodeError> {
        let mut a = [0.0f32; CONTROL_COUNT];
        for v in &mut a {
            *v = self.f32()?;
        }
        Ok(NetControls::from_array(a))
    }
    fn controls_q16(&mut self) -> Result<NetControls, DecodeError> {
        let mut a = [0.0f32; CONTROL_COUNT];
        for v in &mut a {
            *v = (f32::from(self.i16()?) / 32767.0).clamp(-1.0, 1.0);
        }
        Ok(NetControls::from_array(a))
    }
    fn role(&mut self) -> Result<Role, DecodeError> {
        Role::from_u8(self.u8()?).ok_or(DecodeError::BadValue("rôle"))
    }
    fn done(&self) -> Result<(), DecodeError> {
        if self.p == self.b.len() {
            Ok(())
        } else {
            Err(DecodeError::BadLength)
        }
    }
}

fn parse_payload(kind: u8, tick: u64, payload: &[u8]) -> Result<Message, DecodeError> {
    let mut r = Reader { b: payload, p: 0 };
    let msg = match kind {
        1 => Message::Hello(Hello {
            role: r.role()?,
            nonce: r.u32()?,
        }),
        2 => {
            let nonce = r.u32()?;
            let code = r.u8()?;
            let role = r.u8()?;
            let result = if code == 0 {
                Ok(Role::from_u8(role).ok_or(DecodeError::BadValue("rôle"))?)
            } else {
                if role != 0 {
                    return Err(DecodeError::BadValue("rôle d'un refus"));
                }
                Err(RefuseReason::from_u8(code).ok_or(DecodeError::BadValue("motif de refus"))?)
            };
            Message::Welcome(Welcome {
                nonce,
                result,
                state_hz: r.u16()?,
            })
        }
        3 => {
            let last_known_tick = r.u64()?;
            let n = usize::from(r.u8()?);
            if n == 0 || n > MAX_INPUTS {
                return Err(DecodeError::BadValue("nombre de commandes"));
            }
            let mut entries: Vec<InputEntry> = Vec::with_capacity(n);
            for _ in 0..n {
                let e = InputEntry {
                    tick: r.u64()?,
                    controls: r.controls_f32()?,
                };
                if entries.last().is_some_and(|p| p.tick >= e.tick) {
                    return Err(DecodeError::BadValue("pas de commandes non croissants"));
                }
                entries.push(e);
            }
            Message::Input(InputMsg {
                last_known_tick,
                entries,
            })
        }
        4 => {
            let acked_input_tick = r.u64()?;
            let status = CableStatus::from_u8(r.u8()?).ok_or(DecodeError::BadValue("câble"))?;
            let tension_n = r.f32()?;
            let n = usize::from(r.u8()?);
            if n > MAX_AIRCRAFT {
                return Err(DecodeError::BadValue("nombre d'aéronefs"));
            }
            let mut aircraft = Vec::with_capacity(n);
            for _ in 0..n {
                let role = r.role()?;
                if !role.is_pilot() {
                    return Err(DecodeError::BadValue("aéronef d'un observateur"));
                }
                let pos = [r.f64()?, r.f64()?, r.f64()?];
                let vel = [r.f32()?, r.f32()?, r.f32()?];
                let quat = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
                if !quat_ok(&quat) {
                    return Err(DecodeError::BadValue("quaternion non unitaire"));
                }
                aircraft.push(AircraftState {
                    role,
                    pos,
                    vel,
                    quat,
                    controls: r.controls_q16()?,
                });
            }
            Message::State(NetState {
                tick,
                acked_input_tick,
                aircraft,
                cable: CableState { status, tension_n },
            })
        }
        5 => Message::Ping(r.u64()?),
        6 => Message::Pong(r.u64()?),
        7 => {
            Message::Bye(ByeReason::from_u8(r.u8()?).ok_or(DecodeError::BadValue("motif d'adieu"))?)
        }
        k => return Err(DecodeError::UnknownKind(k)),
    };
    r.done()?;
    Ok(msg)
}

/// Décode un paquet reçu. Ne panique jamais, quel que soit le contenu.
pub fn decode(buf: &[u8]) -> Result<Packet, DecodeError> {
    if buf.len() < MIN_PACKET {
        return Err(DecodeError::TooShort);
    }
    if buf.len() > MAX_PACKET {
        return Err(DecodeError::TooLong);
    }
    if buf[..4] != MAGIC {
        return Err(DecodeError::BadMagic);
    }
    if buf[4] != VERSION {
        return Err(DecodeError::UnsupportedVersion(buf[4]));
    }
    let payload_len = usize::from(u16::from_le_bytes([buf[6], buf[7]]));
    let total = HEADER_LEN + payload_len + CRC_LEN;
    if buf.len() < total {
        return Err(DecodeError::Truncated);
    }
    if buf.len() > total {
        return Err(DecodeError::TooLong);
    }
    let body = &buf[..total - CRC_LEN];
    let stored = u32::from_le_bytes([
        buf[total - 4],
        buf[total - 3],
        buf[total - 2],
        buf[total - 1],
    ]);
    if crc32(body) != stored {
        return Err(DecodeError::BadCrc);
    }
    let kind = buf[5];
    let session = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
    let seq = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
    let mut t = [0u8; 8];
    t.copy_from_slice(&buf[16..24]);
    let tick = u64::from_le_bytes(t);
    let message = parse_payload(kind, tick, &body[HEADER_LEN..])?;
    Ok(Packet {
        header: Header { session, seq, tick },
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::degraded::Rng;

    pub(crate) fn exemple_etat(tick: u64) -> NetState {
        NetState {
            tick,
            acked_input_tick: tick.saturating_sub(7),
            aircraft: vec![
                AircraftState {
                    role: Role::Tug,
                    pos: [1234.5, -678.25, 410.0],
                    vel: [30.0, 1.5, 2.0],
                    quat: [0.0, 0.0, 0.0, 1.0],
                    controls: NetControls {
                        tug_turn: -0.4,
                        ..Default::default()
                    },
                },
                AircraftState {
                    role: Role::Glider,
                    pos: [1200.0, -670.0, 395.0],
                    vel: [29.5, 1.4, 1.0],
                    quat: [0.0, 0.1, 0.0, 0.994_987_4],
                    controls: NetControls {
                        roll: 0.25,
                        pitch: -0.5,
                        ..Default::default()
                    },
                },
            ],
            cable: CableState {
                status: CableStatus::Taut,
                tension_n: 950.5,
            },
        }
    }

    fn exemple_paquet() -> Vec<u8> {
        encode(
            &Header {
                session: 7,
                seq: 42,
                tick: 9000,
            },
            &Message::State(exemple_etat(9000)),
        )
        .unwrap()
    }

    fn messages() -> Vec<Message> {
        vec![
            Message::Hello(Hello {
                role: Role::Glider,
                nonce: 0xDEAD_BEEF,
            }),
            Message::Welcome(Welcome {
                nonce: 5,
                result: Ok(Role::Tug),
                state_hz: 60,
            }),
            Message::Welcome(Welcome {
                nonce: 6,
                result: Err(RefuseReason::RoleTaken),
                state_hz: 60,
            }),
            Message::Input(InputMsg {
                last_known_tick: 880,
                entries: (0..4)
                    .map(|i| InputEntry {
                        tick: 900 + i,
                        controls: NetControls {
                            roll: i as f32 * 0.25,
                            release: 1.0,
                            ..Default::default()
                        },
                    })
                    .collect(),
            }),
            Message::State(exemple_etat(1200)),
            Message::State(NetState {
                tick: 3,
                acked_input_tick: 0,
                aircraft: vec![],
                cable: CableState::default(),
            }),
            Message::Ping(123_456_789),
            Message::Pong(u64::MAX),
            Message::Bye(ByeReason::HostStopped),
        ]
    }

    #[test]
    fn aller_retour_de_chaque_message() {
        for (i, m) in messages().into_iter().enumerate() {
            let h = Header {
                session: 99,
                seq: i as u32,
                tick: 4321,
            };
            let b = encode(&h, &m).unwrap();
            assert!(b.len() <= MAX_PACKET);
            let p = decode(&b).unwrap_or_else(|e| panic!("message {i} : {e}"));
            assert_eq!(p.header.session, 99);
            assert_eq!(p.header.seq, i as u32);
            let attendu = if let Message::State(s) = &m {
                assert_eq!(p.header.tick, s.tick);
                m.clone()
            } else {
                assert_eq!(p.header.tick, 4321);
                m.clone()
            };
            // Les commandes d'un State sont quantifiées : on compare à la quantification près.
            match (&p.message, &attendu) {
                (Message::State(a), Message::State(b)) => {
                    assert_eq!(a.tick, b.tick);
                    assert_eq!(a.cable, b.cable);
                    assert_eq!(a.aircraft.len(), b.aircraft.len());
                    for (x, y) in a.aircraft.iter().zip(&b.aircraft) {
                        assert_eq!(
                            (x.role, x.pos, x.vel, x.quat),
                            (y.role, y.pos, y.vel, y.quat)
                        );
                        for (u, v) in x.controls.to_array().iter().zip(y.controls.to_array()) {
                            assert!((u - v).abs() <= 1.0 / 32767.0, "{u} contre {v}");
                        }
                    }
                }
                (a, b) => assert_eq!(a, b),
            }
        }
    }

    #[test]
    fn taille_d_un_etat_a_deux_aeronefs() {
        let n = exemple_paquet().len();
        // En-tête 24 + CRC 4 + (8 + 1 + 4 + 1) + 2 × (1 + 24 + 12 + 16 + 28).
        assert_eq!(n, 24 + 4 + 14 + 2 * 81);
        // Une fois par 16,7 ms : environ 11 ko/s par client.
        assert!(n * 60 < 20_000);
    }

    #[test]
    fn l_etat_est_idempotent_au_re_encodage() {
        let b = exemple_paquet();
        let p = decode(&b).unwrap();
        let b2 = encode(&p.header, &p.message).unwrap();
        assert_eq!(b, b2);
    }

    #[test]
    fn l_entete_est_celui_documente() {
        let b = encode(
            &Header {
                session: 0x0102_0304,
                seq: 0x0A0B_0C0D,
                tick: 0x1122_3344_5566_7788,
            },
            &Message::Ping(1),
        )
        .unwrap();
        assert_eq!(&b[..4], b"FGNT");
        assert_eq!(b[4], VERSION);
        assert_eq!(b[5], 5);
        assert_eq!(u16::from_le_bytes([b[6], b[7]]), 8);
        assert_eq!(&b[8..12], &[4, 3, 2, 1]);
        assert_eq!(&b[12..16], &[0x0D, 0x0C, 0x0B, 0x0A]);
        assert_eq!(
            &b[16..24],
            &[0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]
        );
        assert_eq!(b.len(), HEADER_LEN + 8 + CRC_LEN);
    }

    #[test]
    fn troncature_a_toutes_les_longueurs_refusee() {
        let b = exemple_paquet();
        for n in 0..b.len() {
            let e = decode(&b[..n]).expect_err("un paquet tronqué doit être refusé");
            assert!(
                matches!(e, DecodeError::TooShort | DecodeError::Truncated),
                "{n} octets : {e:?}"
            );
        }
    }

    #[test]
    fn octets_en_trop_ou_paquet_geant_refuses() {
        let mut b = exemple_paquet();
        b.push(0);
        assert_eq!(decode(&b), Err(DecodeError::TooLong));
        assert_eq!(decode(&vec![0u8; 100_000]), Err(DecodeError::TooLong));
        assert_eq!(
            decode(&vec![0u8; MAX_PACKET + 1]),
            Err(DecodeError::TooLong)
        );
    }

    #[test]
    fn autre_version_refusee_meme_avec_un_crc_valide() {
        let mut b = exemple_paquet();
        b[4] = VERSION + 1;
        let n = b.len() - 4;
        let crc = crc32(&b[..n]);
        b[n..].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(
            decode(&b),
            Err(DecodeError::UnsupportedVersion(VERSION + 1))
        );
        // Sans recalcul du CRC : la version est vérifiée avant le CRC.
        let mut c = exemple_paquet();
        c[4] = 200;
        assert_eq!(decode(&c), Err(DecodeError::UnsupportedVersion(200)));
    }

    #[test]
    fn mauvaise_magie_refusee() {
        let mut b = exemple_paquet();
        b[0] = b'X';
        assert_eq!(decode(&b), Err(DecodeError::BadMagic));
    }

    /// Reconstruit un paquet valide (CRC recalculé) autour d'une charge utile arbitraire.
    fn paquet_avec_charge(kind: u8, payload: &[u8]) -> Vec<u8> {
        let mut o = Vec::new();
        o.extend_from_slice(&MAGIC);
        o.push(VERSION);
        o.push(kind);
        o.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        o.extend_from_slice(&1u32.to_le_bytes());
        o.extend_from_slice(&2u32.to_le_bytes());
        o.extend_from_slice(&3u64.to_le_bytes());
        o.extend_from_slice(payload);
        let crc = crc32(&o);
        o.extend_from_slice(&crc.to_le_bytes());
        o
    }

    #[test]
    fn valeurs_absurdes_refusees() {
        // Rôle inconnu.
        assert!(matches!(
            decode(&paquet_avec_charge(1, &[9, 0, 0, 0, 0])),
            Err(DecodeError::BadValue(_))
        ));
        // Type inconnu.
        assert_eq!(
            decode(&paquet_avec_charge(99, &[])),
            Err(DecodeError::UnknownKind(99))
        );
        // Charge utile trop longue pour un Ping.
        assert_eq!(
            decode(&paquet_avec_charge(5, &[0; 9])),
            Err(DecodeError::BadLength)
        );
        // Input sans commande, ou avec 255 commandes annoncées.
        let mut p = 0u64.to_le_bytes().to_vec();
        p.push(0);
        assert!(matches!(
            decode(&paquet_avec_charge(3, &p)),
            Err(DecodeError::BadValue(_))
        ));
        let mut p = 0u64.to_le_bytes().to_vec();
        p.push(255);
        assert!(decode(&paquet_avec_charge(3, &p)).is_err());
        // State avec une tension NaN.
        let mut p = 0u64.to_le_bytes().to_vec();
        p.push(0);
        p.extend_from_slice(&f32::NAN.to_le_bytes());
        p.push(0);
        assert_eq!(
            decode(&paquet_avec_charge(4, &p)),
            Err(DecodeError::NonFinite)
        );
        // Aéronef au quaternion nul.
        let mut p = 0u64.to_le_bytes().to_vec();
        p.push(0);
        p.extend_from_slice(&0f32.to_le_bytes());
        p.push(1);
        p.push(1);
        p.extend_from_slice(&[0u8; 24 + 12 + 16 + 28]);
        assert!(matches!(
            decode(&paquet_avec_charge(4, &p)),
            Err(DecodeError::BadValue(_))
        ));
    }

    #[test]
    fn l_encodeur_refuse_ce_que_le_decodeur_refuserait() {
        let h = Header::default();
        let mut s = exemple_etat(1);
        s.aircraft[0].pos[0] = f64::NAN;
        assert!(matches!(
            encode(&h, &Message::State(s)),
            Err(EncodeError::Invalid(_))
        ));
        let mut s = exemple_etat(1);
        s.aircraft = vec![s.aircraft[0]; MAX_AIRCRAFT + 1];
        assert_eq!(encode(&h, &Message::State(s)), Err(EncodeError::TooLarge));
        let e = InputEntry {
            tick: 1,
            controls: NetControls::default(),
        };
        let m = Message::Input(InputMsg {
            last_known_tick: 0,
            entries: vec![e, e],
        });
        assert!(matches!(encode(&h, &m), Err(EncodeError::Invalid(_))));
        let m = Message::Input(InputMsg {
            last_known_tick: 0,
            entries: vec![],
        });
        assert!(matches!(encode(&h, &m), Err(EncodeError::Invalid(_))));
    }

    #[test]
    fn toute_mutation_d_un_bit_est_refusee() {
        for b in [exemple_paquet(), {
            encode(
                &Header {
                    session: 1,
                    seq: 2,
                    tick: 3,
                },
                &messages()[3],
            )
            .unwrap()
        }] {
            for i in 0..b.len() * 8 {
                let mut m = b.clone();
                m[i / 8] ^= 1 << (i % 8);
                assert!(decode(&m).is_err(), "le bit {i} muté est passé");
            }
        }
    }

    #[test]
    fn dix_mille_paquets_aleatoires_ne_paniquent_pas() {
        let mut rng = Rng::new(0xF00D);
        let mut acceptes = 0;
        for i in 0..10_000 {
            let n = (rng.next_u64() % 1300) as usize;
            let mut b: Vec<u8> = (0..n).map(|_| rng.next_u64() as u8).collect();
            // Un tiers des paquets reçoivent une en-tête plausible pour que l'analyse aille plus loin.
            if i % 3 == 0 && n >= 8 {
                b[..4].copy_from_slice(&MAGIC);
                b[4] = VERSION;
            }
            if decode(&b).is_ok() {
                acceptes += 1;
            }
        }
        assert_eq!(acceptes, 0, "du bruit pur ne passe pas le CRC-32");
    }

    #[test]
    fn charges_aleatoires_a_crc_valide_ne_paniquent_pas_et_restent_coherentes() {
        let mut rng = Rng::new(0xBEEF);
        let mut acceptes = 0;
        for _ in 0..10_000 {
            let kind = (rng.next_u64() % 9) as u8;
            let n = (rng.next_u64() % 400) as usize;
            let payload: Vec<u8> = (0..n).map(|_| rng.next_u64() as u8).collect();
            let b = paquet_avec_charge(kind, &payload);
            if let Ok(p) = decode(&b) {
                acceptes += 1;
                // Un message accepté se ré-encode et se relit à l'identique.
                let b2 = encode(&p.header, &p.message).expect("ré-encodable");
                assert_eq!(decode(&b2).unwrap(), p);
            }
        }
        // Les types à charge courte (Ping, Pong, Bye, Hello) passent parfois : le test n'est pas vide de sens.
        assert!(acceptes > 0);
    }

    #[test]
    fn mutations_aleatoires_de_plusieurs_bits_refusees() {
        let b = exemple_paquet();
        let mut rng = Rng::new(7);
        for _ in 0..10_000 {
            let mut m = b.clone();
            let flips = 1 + rng.next_u64() % 4;
            for _ in 0..flips {
                let bit = (rng.next_u64() % (m.len() as u64 * 8)) as usize;
                m[bit / 8] ^= 1 << (bit % 8);
            }
            // Deux mutations peuvent s'annuler : on ne compare que si le paquet a vraiment changé.
            if m != b {
                assert!(decode(&m).is_err());
            }
        }
    }
}
