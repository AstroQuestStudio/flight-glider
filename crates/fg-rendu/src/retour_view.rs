//! La touche « revenir en arrière » : reprendre le vol une dizaine de secondes plus tôt, pour refaire une approche, une
//! spirale ou un décollage. Vol en solo seulement : à plusieurs, on ne remonte pas le temps des autres.

use bevy::prelude::*;
use fg_sim::retour::Retour;

use crate::{
    Clock,
    hud::HudState,
    keybinds::{BindAction, Keybinds},
};

#[derive(Resource, Default)]
pub struct RetourVol(Retour);

#[allow(clippy::too_many_arguments)]
pub fn retour(
    mut retour: ResMut<RetourVol>,
    mut clock: ResMut<Clock>,
    mut hud: ResMut<HudState>,
    keys: Res<ButtonInput<KeyCode>>,
    keybinds: Res<Keybinds>,
    lan: Res<crate::lan_play::Lan>,
    salon: Option<Res<crate::salon::SalonMode>>,
) {
    if !matches!(*lan, crate::lan_play::Lan::Off) || salon.is_some() {
        return;
    }
    if !keys.just_pressed(keybinds.key(BindAction::Rewind)) {
        retour.0.noter(&clock.sim);
        return;
    }
    let Some(sim) = retour.0.revenir(&clock.sim) else {
        hud.annonce = Some(("RETOUR · rien de plus ancien.", std::time::Instant::now()));
        return;
    };
    let (vitesse, pause) = (clock.speed, clock.paused);
    *clock = Clock::from_sim(clock.scenario, sim);
    (clock.speed, clock.paused) = (vitesse, pause);
    hud.annonce = Some((
        "RETOUR · le vol reprend dix secondes plus tôt.",
        std::time::Instant::now(),
    ));
}
