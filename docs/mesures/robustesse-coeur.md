# Robustesse du cœur sur scénarios longs (CA-08)

Pilote pseudo-aléatoire reproductible, 300 s simulées par scénario, 240 Hz. Vérifications à chaque pas : voir `crates/fg-sim/tests/robustesse.rs`.

| Scénario | Statut final | Destruction | V max (km/h) | n min / max | Hauteur min (m) | Gain d'énergie max (W/kg) | Largage du câble (m) |
|---|---|---|---|---|---|---|---|
| ASK 21 · air calme · vol libre 800 m · pilote fou | Crashed | Impact (pas 26269) | 262 | -1.5 / 5.8 | 7.7 | 0 | — |
| ASK 21 · air calme · vol libre 800 m · pilote stabilisé | Flying | — | 194 | -0.4 / 4.3 | 199.9 | 0 | — |
| ASK 21 · air calme · vol libre 50 m · pilote fou | Crashed | Impact (pas 3053) | 124 | 0.3 / 1.4 | 2.3 | 0 | — |
| ASK 21 · air calme · remorquage depuis le sol · pilote fou | Crashed | Impact (pas 6157) | 104 | -0.0 / 1.3 | 0.5 | 130 | — |
| ASK 21 · air calme · remorquage depuis le sol · pilote stabilisé | Flying | — | 130 | 0.0 / 1.6 | 0.5 | 118 | 740 |
| ASK 21 · belle journée · vol libre 800 m · pilote fou | Crashed | Impact (pas 14969) | 290 | -3.4 / 7.0 | 1.9 | 77 | — |
| ASK 21 · belle journée · vol libre 800 m · pilote stabilisé | Flying | — | 216 | -1.3 / 5.6 | 112.8 | 190 | — |
| ASK 21 · belle journée · vol libre 50 m · pilote fou | Crashed | Impact (pas 2392) | 138 | -0.0 / 1.7 | 3.0 | 19 | — |
| ASK 21 · belle journée · remorquage depuis le sol · pilote fou | Crashed | Impact (pas 5365) | 84 | 0.0 / 0.7 | 0.5 | 105 | — |
| ASK 21 · belle journée · remorquage depuis le sol · pilote stabilisé | Flying | — | 148 | -0.0 / 2.2 | 0.5 | 154 | 723 |
| ASK 21 · journée violente · vol libre 800 m · pilote fou | Crashed | Overload (pas 4635) | 190 | -5.9 / 7.1 | 704.9 | 667 | — |
| ASK 21 · journée violente · vol libre 800 m · pilote stabilisé | Crashed | Overload (pas 4636) | 209 | -4.4 / 9.2 | 720.4 | 878 | — |
| ASK 21 · journée violente · vol libre 50 m · pilote fou | Crashed | Impact (pas 1082) | 165 | -2.4 / 3.0 | 5.4 | 368 | — |
| ASK 21 · journée violente · remorquage depuis le sol · pilote fou | Crashed | Impact (pas 7096) | 115 | -0.3 / 1.2 | 0.4 | 143 | — |
| ASK 21 · journée violente · remorquage depuis le sol · pilote stabilisé | Crashed | Impact (pas 9440) | 130 | -0.3 / 1.5 | 0.4 | 148 | — |
| ASH 31 Mi · air calme · vol libre 800 m · pilote fou | Crashed | Overload (pas 9514) | 274 | -2.3 / 5.9 | 233.4 | 0 | — |
| ASH 31 Mi · air calme · vol libre 800 m · pilote stabilisé | Crashed | Impact (pas 59635) | 213 | -0.6 / 4.7 | 1.4 | 0 | — |
| ASH 31 Mi · air calme · vol libre 50 m · pilote fou | Crashed | Impact (pas 1386) | 147 | 0.0 / 1.0 | 3.2 | 0 | — |
| ASH 31 Mi · air calme · remorquage depuis le sol · pilote fou | Crashed | Impact (pas 10415) | 121 | -0.0 / 1.2 | 0.4 | 159 | — |
| ASH 31 Mi · air calme · remorquage depuis le sol · pilote stabilisé | Flying | — | 150 | -0.0 / 2.2 | 0.4 | 86 | 740 |
| ASH 31 Mi · belle journée · vol libre 800 m · pilote fou | Crashed | Flutter (pas 6542) | 303 | -1.0 / 3.9 | 348.7 | 55 | — |
| ASH 31 Mi · belle journée · vol libre 800 m · pilote stabilisé | Crashed | Impact (pas 56701) | 229 | -1.0 / 5.1 | 1.5 | 161 | — |
| ASH 31 Mi · belle journée · vol libre 50 m · pilote fou | Crashed | Impact (pas 2266) | 151 | 0.5 / 1.5 | 3.1 | 24 | — |
| ASH 31 Mi · belle journée · remorquage depuis le sol · pilote fou | Crashed | Impact (pas 7058) | 110 | 0.0 / 1.0 | 0.4 | 166 | — |
| ASH 31 Mi · belle journée · remorquage depuis le sol · pilote stabilisé | Crashed | Impact (pas 24209) | 197 | -0.1 / 3.8 | 0.4 | 146 | — |
| ASH 31 Mi · journée violente · vol libre 800 m · pilote fou | Crashed | Overload (pas 1623) | 202 | -4.3 / 3.4 | 688.8 | 471 | — |
| ASH 31 Mi · journée violente · vol libre 800 m · pilote stabilisé | Crashed | Impact (pas 37374) | 240 | -2.0 / 6.4 | 1.7 | 436 | — |
| ASH 31 Mi · journée violente · vol libre 50 m · pilote fou | Crashed | Impact (pas 1225) | 158 | -1.2 / 1.5 | 3.1 | 122 | — |
| ASH 31 Mi · journée violente · remorquage depuis le sol · pilote fou | Crashed | Impact (pas 11253) | 126 | -0.2 / 0.8 | 0.2 | 131 | — |
| ASH 31 Mi · journée violente · remorquage depuis le sol · pilote stabilisé | Crashed | Impact (pas 8624) | 127 | -0.2 / 0.8 | 0.4 | 150 | — |

## Lecture

- **Vérifié** : sur ces scénarios, aucune valeur non finie, aucun quaternion dénormé, aucune pénétration du sol de plus de 2 m, aucun gain d'énergie spécifique au-delà de 3 000 W/kg par pas (seuil fixé avant la mesure ; maximum observé dans le tableau), aucun largage fantôme, `Crashed` absorbant, destructions par impact près du sol et par collision près du remorqueur.
- **Pilote fou** : secoue toutes les commandes ; il finit presque toujours détruit, ce qui est attendu. Il sert à mettre le cœur sous contrainte, pas à mesurer quoi que ce soit de réaliste.
- **Pilote stabilisé** : ailes à plat, vitesse 30 m/s, cap tenu au roulage, plus une perturbation aléatoire. C'est un régulateur proportionnel très simple : plusieurs de ses vols finissent détruits (oscillation de vitesse après une rafale, surtout sur l'ASH 31 chargé). **Ce n'est pas une mesure de la qualité de pilotage du simulateur**, seulement de sa robustesse numérique.
- **Largage du câble** : renseigné quand le remorquage va jusqu'au largage automatique ; le test exige qu'au moins un vol y parvienne, sinon le contrôle du largage fantôme ne serait pas exercé.
- **Non couvert** : pannes autres que celle du remorqueur, cisaillement extrême, vol d'onde ou de pente, atterrissage en campagne, réseau, 5 000 s de vol continu ; un seul terrain (procédural d'essai) ; aucune revue par un instructeur.
- Les trajectoires dépendent de la plate-forme (libm) : ce tableau a été produit sous Windows ; le test, lui, n'asserte que les invariants et non ces valeurs.
