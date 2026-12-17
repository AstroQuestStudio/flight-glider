# 17 — Formation au remorquage : métriques, seuils NON VÉRIFIÉS, questions aux instructeurs

*30/11/2026. Module `crates/fg-sim/src/training.rs`, tests `crates/fg-sim/tests/training.rs`. Outil d'entraînement, **pas une évaluation officielle** : la note ne dit rien de la sécurité réelle d'un remorquage.*

## 1. Principe

Le formateur `TowTrainer` regarde, pas à pas (`observe(&Snapshot, dt)`), un remorquage où le joueur pilote le **remorqueur** et où le planeur est piloté par l'IA (`tow::autopilot`). Il ne modifie rien dans le cœur : mêmes empreintes de rejeu avec ou sans formateur (test `le_formateur_n_altere_pas_la_simulation`). `TowReport` convertit les mesures en une note de 0 à 100 (100 moins des pénalités plafonnées par métrique) et en remarques classées `Critique > Grave > Attention > Info`.

**Aucun seuil ci-dessous n'est sourcé.** Ce sont des valeurs d'essai choisies pour que le remorquage standard de l'IA note au-dessus de 80 et qu'un virage brutal note nettement moins. Elles doivent être validées (ou remplacées) avec les instructeurs de Corbas. Les maxima de pénalité sont de simples choix de pondération. `TrainingThresholds::default()` les regroupe : aucune valeur n'est enfouie dans le code.

## 2. Métriques et seuils d'essai (NON VÉRIFIÉS)

Pour chaque durée ou compteur : « signalé » au-dessus de la première valeur (gravité Attention), « grave » à partir de la seconde ; la pénalité croît linéairement entre les deux jusqu'au maximum indiqué.

| Métrique | Mesure | Signalé | Grave | Pénalité max | Remarque |
|---|---|---|---|---|---|
| (a) Câble tendu | temps au-dessus de 60 % du faible maillon | 3 s | 10 s | 12 | seuil de 60 % NON VÉRIFIÉ |
| (a) Câble presque rompu | temps au-dessus de 90 % du faible maillon | 0,5 s | 2 s | 15 | seuil de 90 % NON VÉRIFIÉ |
| (a) Câble mou | passages en mou (tension < 3 % du faible maillon après être montée au-dessus de 12 %) | > 0 | 3 | 8 | hystérésis 3 % / 12 % NON VÉRIFIÉE |
| (a) À-coups | montée de tension ≥ 30 % du faible maillon en 0,5 s | > 0 | 3 | 8 | NON VÉRIFIÉ |
| (b) Montée | écart-type de la vitesse verticale du remorqueur | 0,6 m/s | 1,2 m/s | 8 | NON VÉRIFIÉ |
| (c) Vitesse | écart quadratique moyen à 110 km/h (vitesse sol du remorqueur) | 3 m/s | 6 m/s | 8 | NON VÉRIFIÉ ; voir limites |
| (d) Inclinaison | inclinaison maximale du remorqueur | 20° | 30° | 10 | NON VÉRIFIÉ |
| (d) Taux de virage | taux maximal | 6 °/s | 8 °/s | 10 | le plein braquage du jeu fait 12 °/s (0,21 rad/s, ≈ 31°), donc au-delà du seuil « trop serré » ; mesuré : −0,08 m/s de montée à 0,15 rad/s, −0,18 à 0,18, −0,29 à 0,20, −0,43 à 0,22 (vol complet) |
| (d) Brutalité | variation maximale du taux de virage sur 0,5 s | 3,5 °/s² | 9 °/s² | 12 | une rampe de 4 s vers 60 % du taux maximal donne ≈ 1,3 °/s² (calcul) ; l'inversion à fond toutes les secondes donne ≈ 35 °/s² (mesuré) |
| (e) Position haute | temps à plus de +5° au-dessus de la trajectoire du remorqueur | 3 s | 8 s | 10 | NON VÉRIFIÉ |
| (e) Position basse | temps à moins de −3° | 1 s | 4 s | 12 | NON VÉRIFIÉ ; la position basse relève la queue du remorqueur (à confirmer) |
| (e) Hors de l'axe | temps à plus de 8° à gauche ou à droite | 4 s | 10 s | 6 | NON VÉRIFIÉ |
| (f) Rupture du faible maillon | événement | — | oui | 35 | |
| (f) Collision planeur-remorqueur | événement | — | oui (Critique) | 60 | |
| (f) Largage prématuré | largage propre sous 50 % de la hauteur prévue | — | — | 0 | remarque d'attention « note partielle », sans pénalité (le remorqueur n'y est pour rien) |

Autres réglages : mise en place de **5 s** au départ en l'air (le planeur se cale derrière le remorqueur : ni à-coups, ni position, ni régularité pendant ce temps) ; fenêtre glissante de 0,5 s pour les à-coups et la brutalité ; un virage est « en cours » au-delà de 0,04 rad/s.

La position du planeur est l'angle, vu du remorqueur, entre la ligne remorqueur-planeur et la **trajectoire** du remorqueur (sa vitesse) : positive vers le haut, et vers la gauche. À la distance de câble, 1° vaut ≈ 1,1 m.

## 3. Largage

`Largage::Propre` (poignée tirée), `Automatique` (largage de sécurité du remorqueur trop haut), `RuptureFaibleMaillon` (note lourdement pénalisée), `EnCours` (câble encore en place à la fin). La hauteur de largage est la hauteur du planeur au-dessus du sol. Exemple de remarque : « Largage propre à 410 m ».

## 4. Scénarios de formation

| Scénario | Réglages (existants) | Événement scripté | Ce qui manque au cœur |
|---|---|---|---|
| `Standard` | `Scenario::remorque()`, belle journée, Commodore 180, câble de 60 m, palonnier automatique du planeur | — | — |
| `VentDeTravers` | vent de 8 m/s perpendiculaire au cap de piste | — | l'IA du remorqueur régule sa vitesse sol et ne dérive pas : le vent déporte seulement le planeur (ce qui pénalise la position latérale) |
| `Turbulence` | turbulence ×1,5, w* = 2,5 m/s | — | — |
| `RuptureDuFaibleMaillon` | base, `rope_break_at_s` = 30 s | rupture du câble en plein brin à 30 s, indépendante de la tension (18/12/2026, PR rupture programmée ; avant : faible maillon 4 kN en forte turbulence, rupture vers 29 s) | Mesuré : rupture à 172 m de hauteur, traction maximale 2 058 N sous les 6 000 N du faible maillon ; le compte rendu écrit « rupture du câble » (et non « du faible maillon ») quand la traction reste sous 90 % de la limite. Le nom du scénario garde « faible maillon » pour la compatibilité de la ligne de commande. |
| `LargagePrematureDuPlaneur` | base | le planeur tire la poignée à 25 s (≈ 150 m) | **À faire : un planeur à IA qui largue par erreur** (aujourd'hui, commande scriptée) |
| `CableMou` | base | gaz du remorqueur à 70 % de 20 s à 24 s (commande `tug_throttle` existante) | **À faire : une vraie panne propre au cœur** (aujourd'hui, baisse de gaz scriptée) ; à 60 % ou moins, le câble casse ou le planeur largue |

Rien n'a été ajouté à `fg-vol`.

## 5. Limites connues

- **La note mesure aussi l'IA du planeur.** Le pilote automatique du planeur (`tow::autopilot`) est approximatif : en remorquage standard il oscille de ±6° autour de l'axe et reste jusqu'à 9° sous la trajectoire du remorqueur pendant une dizaine de secondes. Ces écarts comptent dans les durées de position. Le remorquage standard note ≈ 88 pour cette raison. En vent de travers et en turbulence, l'IA est déportée de 15° à 30°, sans que le pilote remorqueur n'y puisse grand-chose.
- **Vitesse** : le remorqueur est régulé en vitesse sol ; sa vitesse air n'existe pas dans le cœur. La traction du câble la fait baisser de 1 à 2 m/s (écart quadratique ≈ 1,4 m/s en remorquage normal).
- **Position** : centre de gravité du planeur, pas son crochet de nez ; trajectoire du remorqueur, pas son sillage réel (non modélisé).
- **Pas de jugement de sécurité réel**, pas de réaction après le largage (dégagement du remorqueur non noté).
- Le formateur n'observe que le premier remorquage d'une séance : il s'arrête de compter quand le câble est largué ou rompu.

## 6. Questions à poser aux instructeurs de Corbas

1. **Vitesse de remorquage** : quelle vitesse indiquée visez-vous (110 km/h est une hypothèse) ? Quelle tolérance avant de la juger irrégulière (±5, ±10 km/h) ? Dépend-elle du planeur remorqué et du remorqueur ?
2. **Montée** : quelle pente ou quel taux de montée en remorquage ? Quelle irrégularité de montée gêne le pilote du planeur ?
3. **Virages** : inclinaison maximale en remorquage, à quelle hauteur le premier virage est-il permis, quel taux de virage est « normal » ? À partir de quel taux ou de quelle inclinaison un virage est-il « trop serré » ? Comment entrer et sortir d'un virage (durée de la rampe) ?
4. **Position du planeur** : où doit-il se tenir (haute, dans l'axe, basse) ? Quel écart angulaire ou en mètres est toléré en haut, en bas, latéralement ? La position haute ou basse est-elle jugée selon l'horizon ou selon le sillage de l'avion ? Un planeur « en position basse » est-il toujours dangereux, ou seulement au-delà d'un certain angle ? Que ressent le pilote remorqueur dans chaque cas (tangage, tension) ?
5. **Câble** : tension perçue normale ? À partir de quelle durée un câble très tendu ou à-coups inquiète-t-il ? Quels sont les faibles maillons réellement utilisés côté remorqueur et côté planeur ? Que fait-on face à un câble mou ?
6. **Largage** : à quelle hauteur largue-t-on d'habitude ? Qui décide ? Quelle manœuvre suit le largage pour le remorqueur (virage, descente) ? Qu'est-ce qu'un largage « propre » ?
7. **Incidents** : rupture du faible maillon (conduite à tenir, hauteurs), largage prématuré du planeur, panne moteur à différentes hauteurs : lesquels faut-il absolument faire pratiquer ?
8. **Notation** : existe-t-il déjà une grille de progression des pilotes remorqueurs (qualification, vol de contrôle) à reprendre ? Quels défauts sont éliminatoires, lesquels seulement à corriger ? Faut-il noter à part le décollage et la prise de cap ?

## 7. Sources

Aucune source externe pour les seuils : ce sont des valeurs d'essai. Pour les caractéristiques du câble et du faible maillon, voir `docs/recherche/11-remorqueurs-et-cable.md` §3 (guide FAA, Gliding NZ, TOST) ; ces valeurs restent des hypothèses.
