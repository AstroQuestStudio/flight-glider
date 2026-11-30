//! Lien entre la couche réseau (`fg-net`) et le cœur de simulation (`fg-sim`) : un joueur remorqueur et un joueur
//! planeur dans la même simulation (ADR 0006, option A, hôte autoritaire).
//!
//! Le cœur ne simule qu'**un** planeur et **un** remorqueur, mais `fg_sim::Controls` porte déjà les commandes des deux
//! (`tug_*` pour le remorqueur). L'hôte fusionne donc les commandes reçues par rôle en un seul `Controls`, fait avancer
//! `Sim` et diffuse l'état ; aucun aéronef n'est ajouté au cœur.
//!
//! - [`controls`] : réduction des commandes d'un client à son rôle, assainissement, fusion ;
//! - [`state`] : `Snapshot` → `NetState` et `NetState` → [`Pose`] ;
//! - [`host`] : [`LanHost`], l'enveloppe de `Sim` + `fg_net::Host` ;
//! - [`viewer`] : [`LanViewer`], le client qui n'affiche qu'une pose interpolée.
//!
//! Aucune dépendance externe, ni Bevy, ni fenêtre : tout se teste hors carte graphique, avec l'horloge virtuelle de
//! `fg-net` (l'appelant passe `now_us`).

pub mod controls;
pub mod host;
pub mod state;
pub mod viewer;

pub use controls::{
    GliderPart, PartialControls, TugPart, controls_from_role, has_foreign_commands, merge_controls,
    net_from_partial, partial_from_controls,
};
pub use host::{FrameReport, GliderFallback, LanHost, LanHostConfig, LanHostStats};
pub use state::{BodyPose, Pose, attitude_error, euler_of, pose_from_state, state_from_snapshot};
pub use viewer::{LanViewer, LanViewerConfig};
