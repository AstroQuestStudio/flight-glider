# Fidélité de la polaire de l'ASK 21 (banc `fidelite_ask21`)

Généré par `FG_FIDELITE_ECRIRE=1 cargo test -p fg-vol --test fidelite_ask21 -- --nocapture`.

**Référence** : catalogue de polaires de XCSoar (`src/Polar/PolarStore.cpp`, GPL-2.0-or-later), entrée « ASK-21 », 468 kg : (74,1 km/h ; −0,67 m/s), (101,9 ; −0,90), (166,7 ; −2,68). L'origine de ces points n'est pas citée par XCSoar.

**Méthode** : parabole par les trois points, ramenée à 520 kg (échelle √(m₂/m₁) = 1.0541 sur vitesses et chutes) ; simulateur mesuré en vol d'équilibre (12 s de stabilisation, 10 s de moyenne) à 200 m.

**Limites** : densité de l'air à 200 m non corrigée (≈ 2 %) ; la parabole interpole trois points, ce n'est pas une mesure ; aucun vol réel n'est comparé ici.

| Vitesse réf. (km/h, 468 kg) | Vitesse simulée (km/h, 520 kg) | Chute publiée (m/s) | Chute simulée (m/s) | Écart |
|---|---|---|---|---|
| 74.1 (point publié) | 78.1 | 0.71 | 0.67 | -4.8 % |
| 85.0 | 89.6 | 0.76 | 0.73 | -4.2 % |
| 95.0 | 100.1 | 0.86 | 0.83 | -3.5 % |
| 101.9 (point publié) | 107.4 | 0.95 | 0.92 | -3.3 % |
| 120.0 | 126.5 | 1.29 | 1.24 | -3.4 % |
| 140.0 | 147.6 | 1.83 | 1.77 | -3.2 % |
| 166.7 (point publié) | 175.7 | 2.82 | 2.78 | -1.7 % |

| Grandeur | Publiée (parabole, 520 kg) | Simulée | Écart |
|---|---|---|---|
| Finesse maximale | 32.8 à 93 km/h | 34.1 à 92 km/h | +4.1 % |
| Chute minimale (m/s) | 0.70 | 0.67 | -3.9 % |

**Seuil écrit avant la mesure** : écart de chute ≤ 10 % aux trois points publiés. **Résultat** : pire écart 4.8 % → atteint.

## Décrochage (manuel de vol, sans aérofreins)

Source : manuel de vol de l'ASK 21, révision TN 4b du 12/12/2012 (alexander-schleicher.de, `210_TM04B_E_HB.pdf`) : « The speed at which the stall takes place depends on the payload », 65 km/h à 470 kg, 74 km/h à 600 kg (68 et 77 km/h aérofreins sortis).

Méthode : décélération progressive depuis 110 km/h (le manche est tiré par paliers de 0,012 par seconde tant que la vitesse ne baisse pas d'au moins 1 km/h par seconde) ; « décroché » = fraction d'écoulement attaché sous 0,5 ; vitesse indiquée déduite de la vitesse vraie et de la densité. **Limites** : le manuel donne des vitesses *indiquées*, donc avec l'erreur de position de l'anémomètre (page « Airspeed position error ») que le modèle n'a pas ; le seuil 0,5 et la vitesse de décélération sont des choix, la vitesse mesurée en dépend de quelques km/h ; la vitesse « théorique » est celle de CLmax en vol rectiligne, sans dynamique.

| Masse | Aérofreins | Manuel | Modèle (théorique, CLmax, sans aérofreins) | Modèle (mesuré) | Écart mesuré |
|---|---|---|---|---|---|
| 470 kg | rentrés | 65 km/h | 57.5 km/h | 60.3 km/h | -4.7 km/h |
| 600 kg | rentrés | 74 km/h | 65.0 km/h | 69.3 km/h | -4.7 km/h |
| 470 kg | sortis | 68 km/h | 57.5 km/h | 70.2 km/h | +2.2 km/h |
| 600 kg | sortis | 77 km/h | 65.0 km/h | 78.4 km/h | +1.4 km/h |

**Seuil écrit avant la mesure** : écart ≤ 5 km/h aux deux masses. **Résultat** : pire écart 4.7 km/h → atteint.

## Piqué à 45° aérofreins sortis (manuel de vol)

Source : manuel de vol de l'ASK 21, TN 4b, § IV.7 : en piqué à 45° aérofreins sortis, la vitesse reste sous VNE = 280 km/h et atteint 232 km/h à 600 kg.

Méthode : lancé à 100 km/h à 3 000 m, assiette tenue à −45° par un régulateur sur la profondeur pendant 40 s, aérofreins à fond ; vitesse équivalente moyenne sur les 5 dernières secondes. **Limites** : le manuel ne dit ni l'altitude ni l'indication (indiquée ou vraie) de ses 232 km/h, ni si la vitesse était stabilisée ; le régulateur est le mien.

**⚠ Ligne calibrée, pas validée** : la traînée des aérofreins (`cd_brake` = 0,080) a été ajustée sur ce point précis (avant : 0,031, soit 311 km/h, +34 % et au-delà de VNE). L'accord à 600 kg est donc obtenu par construction ; seules les lignes 520 et 470 kg (sous VNE, plus lentes) et le décrochage aérofreins sortis sont des contrôles indépendants. À 100 km/h aérofreins à fond, la finesse du modèle est maintenant ≈ 6 : plausible mais NON VÉRIFIÉ (le manuel extrait ne donne pas la pente d'approche).

| Masse | Manuel | Modèle | Écart | Assiette tenue | Accélération résiduelle |
|---|---|---|---|---|---|
| 600 kg | 232 km/h | 234 km/h | +0.7 % | -45.0° | +0.01 m/s² |
| 520 kg | (non donné) | 217 km/h | — | -45.0° | +0.00 m/s² |
| 470 kg | (non donné) | 206 km/h | — | -45.0° | -0.00 m/s² |

**Seuil écrit avant la mesure** : écart ≤ 10 % à 600 kg et vitesse < VNE aux trois masses. **Résultat** : pire écart 0.7 % ; sous VNE : oui → atteint.

## Limites de vitesse (certificat de type EASA)

Source : fiche de données de certification de type EASA de l'ASK 21 (TCDS) : VA = 180 km/h, VNE = 280 km/h. La mise en page du PDF mêle les colonnes ; la lecture de VT (remorquage aérien) et VW (treuil) est incertaine et n'est pas reprise ici.

| Grandeur | TCDS | Code (`StructuralLimits::ask21`) |
|---|---|---|
| VA | 180 km/h | 180 km/h |
| VNE | 280 km/h | 280 km/h |

Les facteurs de charge du code (+6,5/−4,0 g à VA, +5,3/−3,0 g à VNE) **ne sont confirmés par aucun des deux documents téléchargés** : le manuel (extrait) ne donne que +3,5 g / −0 g aérofreins sortis, que le code ne modélise pas (voir TODO FID-01).

## Vrille (annexe 2 de la TN 4b du manuel de vol)

Source : annexe 2 de la TN 4b (« Spin training with the ASK 21 »), résumé d'essais en vol. Valeurs de la vrille normale : assiette moyenne 40 à 50° nez bas (oscillation de ±15° à ±30°), vitesse de rotation de 90 à 140 °/s, perte d'altitude ≈ 60 m par tour (46 à 79 m), vitesse indiquée oscillant entre 56 et 74 km/h (et « peu fiable » d'après le manuel lui-même), sortie par palonnier inverse suivi, après une courte pause, du manche en avant : jusqu'à 1,5 tour supplémentaire, ≈ 5 s.

Méthode : ASK 21 à 520 kg, 2 500 m, décélération douce depuis 75 km/h, puis plein cabré et plein palonnier à gauche ; mesures de 25 s à 40 s ; sortie : palonnier inverse à fond, manche maintenu 0,5 s puis à −0,3, ailerons neutres. **Limites** : un seul centrage et une seule masse (le manuel montre une forte dépendance au centrage et à l'inertie) ; une seule entrée ; pas de vrille sur le dos ; la sortie est mesurée jusqu'à l'arrêt de la rotation, pas jusqu'au vol horizontal (le manuel ne chiffre pas cette perte d'altitude pour la vrille normale).

| Grandeur | Manuel | Modèle | Critère (écrit avant) | Verdict |
|---|---|---|---|---|
| Vitesse de rotation | 90 à 140 °/s | 110 °/s | dans la plage | atteint |
| Assiette moyenne | 40 à 50° nez bas | -51.8° | plage ± 5° | atteint |
| Perte d'altitude par tour | ≈ 60 m (46 à 79) | 89 m | plage ± 10 % | NON atteint |
| Vitesse indiquée | 56 à 74 km/h (peu fiable) | 95 km/h | dans la plage | NON atteint |
| Oscillation d'assiette (crête à crête) | ±15° à ±30° (≥ 30° crête à crête) | 0.4° | ≥ 20° | NON atteint |
| Sortie après palonnier inverse | ≤ 1,5 tour, ≈ 5 s | 0.25 tour en 1.8 s | ≤ 1,5 tour | atteint |

**Écarts connus, non corrigés** (voir TODO FID-01) : les lignes « NON atteint » ci-dessus. En particulier la vrille simulée est parfaitement régulière (le manuel décrit une oscillation en tangage à chaque tour ou tous les trois tours selon le centrage). Seuls la vitesse de rotation et la sortie sont assertés par le test ; les autres lignes sont rapportées sans faire échouer la CI. Aucun recalage : régler la traînée décrochée et l'inertie sur ces seules valeurs serait circulaire, et le manuel montre que la vrille dépend du centrage et de l'inertie, que le modèle fixe.

## Finesse aérofreins sortis (CS-22.75)

Source, relue le 18/12/2026 dans le CS-22 amendement 3 de l'AESA (annexe à la décision ED 2021/013/R) : **CS 22.75** « It must be shown that the sailplane has a glide slope not flatter than one in seven at a speed of 1.3 VS0 with air brakes extended at maximum weight. » ; **CS 22.49(a)** « VS0 is the stalling speed (CAS) [...] with: (1) landing gear extended; (2) wing-flaps in the landing position; (3) air brakes retracted or extended whichever position results in the lowest value of VS0; (4) maximum weight; and (5) c.g. in the most unfavourable position ». VS0 est donc la vitesse de décrochage **la plus basse** des deux positions d'aérofreins, au poids maximal (600 kg) et au centrage le plus défavorable ; pour l'ASK 21 le manuel donne 74 km/h (aérofreins rentrés), d'où 1,3·VS0 ≈ 96,2 km/h. **C'est une borne que tout planeur certifié respecte, pas la finesse de l'ASK 21.** Le centrage le plus défavorable n'est pas modélisé (un seul centrage).

| Vitesse d'essai (1,3·VS0) | Origine de VS0 | Exigence | Modèle (finesse, chute) | Verdict |
|---|---|---|---|---|
| 90.1 km/h | VS0 du modèle (69.3 km/h mesuré) | ≤ 7 | 7.29 (3.9 m/s) | **NON atteint** |
| 96.2 km/h | VS0 du manuel (74 km/h) : l'avion réel | ≤ 7 | 6.96 (4.2 m/s) | atteint |

**Autres bornes du CS-22 vérifiées ici** : CS 22.49(b)(1), décrochage ≤ 80 km/h aérofreins rentrés au poids maximal (le modèle donne 69.3 km/h) ; CS 22.73, pas de dépassement de VNE en piqué à 45° aérofreins sortis (voir le piqué plus haut : 232 km/h pour VNE = 280).

### Frontière des aérofreins (étude)

Les aérofreins du modèle ont deux coefficients : la traînée supplémentaire `cd_brake` (calée sur le piqué à 45° du manuel, 232 km/h) et la perte de portance `cl_brake` (non sourcée à l'origine, −0,07). Trois exigences portent sur eux : le **piqué à 45°** (232 km/h à 600 kg, manuel), le **décrochage aérofreins sortis** (68 / 77 km/h à 470 / 600 kg, manuel) et la **finesse ≤ 7** à 1,3·VS0 (CS 22.75). Mesures à 600 kg :

| `cd_brake` | `cl_brake` | Piqué à 45° | Décrochage aérofreins 600 kg | Décrochage aérofreins 470 kg | Finesse à 96,2 km/h | Finesse à 90,1 km/h | Exigences tenues |
|---|---|---|---|---|---|---|---|
| 0.080 | -0.07 | 232 km/h (-0.0 %) | 73.7 km/h (-3.3) | 65.6 km/h (-2.4) | 7.57 | 7.94 | piqué ±10 %, décrochage ±5 km/h |
| 0.080 | -0.18 | 233 km/h (+0.5 %) | 76.5 km/h (-0.5) | 68.9 km/h (+0.9) | 7.12 | 7.46 | piqué ±10 %, décrochage ±5 km/h, décrochage ±2 km/h |
| 0.080 | -0.22 | 234 km/h (+0.7 %) | 78.4 km/h (+1.4) | 70.2 km/h (+2.2) | 6.96 | 7.29 | piqué ±10 %, décrochage ±5 km/h, finesse (manuel) ≤ 7 |
| 0.080 | -0.24 | 234 km/h (+0.7 %) | 81.6 km/h (+4.6) | 70.8 km/h (+2.8) | 6.88 | 7.21 | piqué ±10 %, décrochage ±5 km/h, finesse (manuel) ≤ 7 |
| 0.080 | -0.26 | 234 km/h (+0.8 %) | 79.2 km/h (+2.2) | 71.4 km/h (+3.4) | 6.80 | 7.12 | piqué ±10 %, décrochage ±5 km/h, finesse (manuel) ≤ 7 |
| 0.080 | -0.28 | 234 km/h (+0.8 %) | 79.9 km/h (+2.9) | 72.1 km/h (+4.1) | 6.72 | 7.04 | piqué ±10 %, décrochage ±5 km/h, finesse (manuel) ≤ 7 |
| 0.080 | -0.30 | 234 km/h (+0.8 %) | 80.6 km/h (+3.6) | 72.8 km/h (+4.8) | 6.64 | 6.95 | piqué ±10 %, décrochage ±5 km/h, finesse (manuel) ≤ 7, finesse (modèle) ≤ 7 |
| 0.090 | -0.07 | 220 km/h (-5.1 %) | 72.9 km/h (-4.1) | 65.8 km/h (-2.2) | 7.03 | 7.39 | piqué ±10 %, décrochage ±5 km/h |
| 0.100 | -0.07 | 210 km/h (-9.5 %) | 75.5 km/h (-1.5) | 65.9 km/h (-2.1) | 6.59 | 6.92 | piqué ±10 %, décrochage ±5 km/h, finesse (manuel) ≤ 7, finesse (modèle) ≤ 7 |

**Lecture** : **Lecture** : `cl_brake` n'agit pas sur le piqué (la portance y est fixée par l'équilibre) : le piqué ne dépend que de `cd_brake`, calée sur le manuel. Au VS0 de l'avion réel (96,2 km/h) la borne du CS 22.75 n'est tenue qu'à partir de `cl_brake` ≈ −0,21 avec `cd_brake` = 0,080 (7,12 à −0,18, 6,96 à −0,22) : valeur retenue **−0,22**, marge de 0,6 % seulement, et le piqué reste à +0,7 %. Au VS0 mesuré du modèle (90,1 km/h, car le modèle décroche 4,7 km/h trop bas), la borne n'est tenue qu'à −0,30, ce qui éloigne le décrochage aérofreins sortis du manuel (+3,6 / +4,8 km/h) : ce critère-là n'est pas retenu, le modèle étant celui de l'avion réel. Tenir la borne par `cd_brake` (0,100 avec `cl_brake` = −0,07) coûte 9,5 % sur le piqué, à la limite du critère de 10 %. **Bruit du banc** : le décrochage aérofreins sortis mesuré saute de +4,6 (−0,24) à +2,2 km/h (−0,26) alors que la loi de portance est monotone : la détection du décrochage (écoulement attaché sous 0,5, décélération par paliers) dépend de la phase de la phugoïde, d'où 1 à 3 km/h d'incertitude par ligne ; **ce critère ne départage donc pas** deux valeurs voisines de `cl_brake`, et son écart à −0,22 (+1,4 / +2,2 km/h, contre −3,3 / −2,4 pour −0,07) ne prouve pas une amélioration. **Ce qui reste hypothèse** : `cl_brake` = −0,22 est choisi pour passer une borne, pas mesuré sur l'avion ; le centrage le plus défavorable (que la borne exige) n'est pas modélisé ; une polaire constructeur avec aérofreins reste nécessaire.

## Décrochage en virage incliné

Principe (aérodynamique classique, pas une donnée du manuel) : à coefficient de portance maximal constant, la vitesse de décrochage vaut Vs·√n, donc **V/√n ne dépend pas de l'inclinaison**. Méthode : ASK 21 à 600 kg, 2 500 m, inclinaison tenue par un régulateur simple, manche tiré par paliers jusqu'au décrochage (écoulement attaché < 0,5). La vitesse à laquelle le décrochage survient dépend du facteur de charge réellement atteint à cet instant (la vitesse oscille : phugoïde) ; c'est pourquoi on compare V/√n, pas V. Critère (écrit avant) : V/√n à ±3 % de la valeur ailes à plat.

| Inclinaison visée | Vitesse au décrochage | Facteur de charge | V/√n | Écart à ailes à plat |
|---|---|---|---|---|
| 0° | 68.4 km/h | 0.86 | 73.6 km/h | +0.0 % |
| 30° | 70.9 km/h | 0.93 | 73.7 km/h | +0.2 % |
| 45° | 95.6 km/h | 1.67 | 74.0 km/h | +0.5 % |
| 60° | pas de décrochage franc en 300 s | | | NON atteint |

**Limites** : à 60° le régulateur tient l'inclinaison (facteur de charge ≈ 2,0) mais l'écoulement n'a pas franchi le seuil de 0,5 en 300 s (la vitesse remonte avant) ; le début de décrochage y est visible vers 108 km/h (écoulement attaché ≈ 0,83), proche du seuil théorique Vs·√2 ≈ 104 km/h, mais ce n'est pas un décrochage mesuré. Aucune donnée du manuel de vol n'est comparée ici : le test vérifie la **cohérence interne** du modèle (la portance maximale ne dépend pas de l'inclinaison), pas la fidélité à l'ASK 21 réel. Au moment du décrochage, l'inclinaison dépasse la valeur visée (54° pour 30° visés, 71° pour 45°, mesuré) : le régulateur ne la tient plus quand l'aile décroche, ce banc ne mesure donc pas un virage stabilisé jusqu'au bout.

### Sensibilité de la vrille (étude, aucun recalage)

Le modèle de décrochage par demi-ailes a deux paramètres non sourcés pour l'ASK 21 (copiés de l'ASH 31) : `plate_cd90` (traînée de la plaque plane à 90° d'incidence, 1,6 ici ; **2,0 est le maximum physique d'une plaque d'allongement infini**) et `post_stall_drop` (chute relative de portance après le décrochage, 0,15). Même entrée de vrille, ASK 21 à 520 kg :

| plate_cd90 | post_stall_drop | Rotation | Perte par tour | Assiette | Vitesse indiquée | Oscillation d'assiette |
|---|---|---|---|---|---|---|
| 1.6 | 0.15 | 110 °/s | 89 m | -51.8° | 95 km/h | 0.4° |
| 1.6 | 0.30 | 107 °/s | 94 m | -52.2° | 97 km/h | 0.7° |
| 1.9 | 0.15 | 99 °/s | 88 m | -49.9° | 84 km/h | 0.4° |
| 1.9 | 0.30 | 95 °/s | 94 m | -50.3° | 86 km/h | 0.6° |
| 2.2 | 0.15 | 90 °/s | 89 m | -47.7° | 77 km/h | 1.0° |
| 2.2 | 0.30 | 87 °/s | 93 m | -48.2° | 78 km/h | 1.6° |

**Lecture** : la rotation et la vitesse indiquée répondent à `plate_cd90` (110 → 90 °/s, 95 → 77 km/h entre 1,6 et 2,2), mais la **perte par tour reste de 88 à 94 m** (manuel : ≈ 60 m) quels que soient les deux paramètres : l'écart de descente n'est pas un problème de réglage de la traînée de plaque, la cause n'est pas identifiée (pistes **non testées** : traînée du fuselage et des empennages dans l'écoulement décroché, inertie, centrage). Dépasser 2,0 pour `plate_cd90` pour se rapprocher de la vitesse indiquée du manuel n'aurait pas de sens physique. Oscillation d'assiette : ≤ 2° partout (manuel : ±15 à ±30°).

Même entrée, `plate_cd90` 1,6 et `post_stall_drop` 0,15, avec le moment piqueur en décrochage profond (`stall_pitch_extra`, choisi à l'origine pour que le planeur ne bascule pas, jamais calé sur le manuel) et les inerties multipliés par une échelle :

| Échelle du moment piqueur | Échelle des inerties | Rotation | Perte par tour | Assiette | Vitesse indiquée | Oscillation | Sortie |
|---|---|---|---|---|---|---|---|
| ×1 | ×0.6 | 110 °/s | 97 m | -54.2° | 104 km/h | 2.8° | 0.15 tour |
| ×1 | ×1.6 | 108 °/s | 81 m | -47.0° | 83 km/h | 0.2° | 0.54 tour |
| ×1 | ×1 | 110 °/s | 89 m | -51.8° | 95 km/h | 0.4° | 0.25 tour |
| ×0.8 | ×1 | 109 °/s | 87 m | -50.5° | 92 km/h | 0.2° | 0.27 tour |
| ×0.6 | ×1 | 109 °/s | 82 m | -47.8° | 86 km/h | 0.3° | 0.32 tour |
| ×0.55 | ×1 | 109 °/s | 79 m | -46.2° | 83 km/h | 1.0° | 0.35 tour |
| ×0.54 | ×1 | 118 °/s | 62 m | -27.9° | 68 km/h | 39.2° | pas de sortie en 30 s |
| ×0.53 | ×1 | 176 °/s | 33 m | -11.4° | 54 km/h | 33.1° | pas de sortie en 30 s |
| ×0.45 | ×1 | 111 °/s | 68 m | -28.9° | 70 km/h | 42.6° | pas de sortie en 30 s |
| ×0.3 | ×1 | 129 °/s | 54 m | -19.4° | 65 km/h | 44.8° | pas de sortie en 30 s |

**Lecture du second tableau** : le moment piqueur est le paramètre qui commande la forme de la vrille. De ×1 à ×0,55 elle reste une vrille raide, régulière, qui s'aplatit peu (perte par tour de 89 à 79 m, assiette de −52 à −46°, presque sans oscillation) et dont la sortie réussit. Vers ×0,54 le modèle bascule dans un autre régime : 118 °/s, ≈ 62 m par tour, 68 km/h et ≈ 39° d'oscillation, soit **quatre grandeurs dans les plages du manuel**, mais l'assiette tombe à −28° (manuel : 40 à 50° nez bas) et la **sortie ne se fait plus**. À ×0,53 il passe dans une vrille à plat (≈ 176 °/s, 33 m par tour, assiette −11°). Entre ×0,3 et ×0,54 les résultats ne sont pas monotones : ces points sont instables d'un réglage à l'autre et ne servent qu'à montrer le basculement. **Conclusion** : aucune valeur de ce paramètre ne reproduit à la fois assiette, rotation, perte par tour, oscillation et sortie ; recaler `stall_pitch_extra` sur la seule perte par tour dégraderait la sortie de vrille, que le manuel décrit comme sûre. Les inerties (×0,6 à ×1,6) font varier la perte par tour de 97 à 81 m. **Essai ponctuel non conservé dans le code** (18/12/2026, traînée transversale de fuselage ajoutée provisoirement : 3 à 12 m² équivalents, contre ≈ 3 m² estimés sans source) : perte par tour de 88 à 83 m, donc la traînée de fuselage seule n'explique pas non plus l'écart.

Même entrée (`plate_cd90` 1,6, `post_stall_drop` 0,15, moment piqueur ×1, 520 kg), avec le **centre de gravité déplacé** (`Airframe::with_cg_shift`, en fraction de la corde moyenne, positif = vers l'arrière). Marge statique de référence : 12 % de corde ; le foyer est donc à 12 % en arrière du centrage de référence. **Ce que le modèle change** : le moment de la force normale de l'aile (`décalage × CN`, présent aussi en décrochage profond), le bras de l'empennage et les efficacités qui en dépendent ; **ce qu'il ne change pas** : les inerties (Huygens ≈ 1 %), `cn_beta`, la position du centrage de référence dans la plage certifiée (inconnue) ; l'annexe 2 de la TN 4b donne des seuils de centrage pour l'entrée en vrille, comparés plus bas.

**Plage certifiée** (TCDS EASA.A.221 éd. 06 du 24/07/2024, § 10, relue le 18/12/2026) : limite avant 234 mm, limite arrière 469 mm derrière le bord d'attaque à l'emplanture, soit 235 mm = **22 % de la corde moyenne du modèle** (1.056 m, surface divisée par l'envergure : une approximation de la corde aérodynamique moyenne). Conséquences, **déduites**, non mesurées sur l'avion : (1) si l'avion est stable à la limite arrière, sa marge à la limite avant dépasse 22 % de corde, plus que la marge de référence du modèle (12 %) : la position du centrage de référence du modèle dans cette plage n'est pas connue, et le point neutre du modèle (+12 %) peut se trouver au-delà de la limite arrière réelle ; (2) le CS 22.201(a) accepte un essai où « la commande longitudinale atteint la butée » sans décrochage : le modèle qui ne décroche plus à centrage avancé de 4 % n'est donc pas, en soi, hors du règlement. L'annexe 2 de la TN 4b (p. 7) cite « 14 à 16 pouces » [355 à 406 mm] comme la plage de centrage où le blocage des commandes en position de pro-vrille est le plus fréquent, avec les plus fortes inerties ; le passage ne dit pas son repère : s'il s'agit de celui du TCDS, cela fait 51 à 73 % de la plage depuis la limite avant (**non vérifié**).

| Décalage du centre de gravité | Marge statique | Rotation | Perte par tour | Assiette | Vitesse indiquée | Oscillation | Écoulement attaché | Sortie |
|---|---|---|---|---|---|---|---|---|
| -6 % | 18 % | 29 °/s | 20 m | -0.0° | 110 km/h | 97.4° | 0.99 | 0.04 tour |
| -4 % | 16 % | 36 °/s | 28 m | -5.3° | 109 km/h | 84.9° | 0.99 | 0.02 tour |
| -2 % | 14 % | 110 °/s | 91 m | -52.5° | 97 km/h | 0.5° | 0.00 | 0.23 tour |
| -1 % | 13 % | 110 °/s | 90 m | -52.2° | 96 km/h | 0.4° | 0.00 | 0.24 tour |
| +0 % | 12 % | 110 °/s | 89 m | -51.8° | 95 km/h | 0.4° | 0.00 | 0.25 tour |
| +4 % | 8 % | 109 °/s | 87 m | -50.6° | 91 km/h | 0.1° | 0.00 | 0.30 tour |
| +8 % | 4 % | 108 °/s | 85 m | -49.3° | 88 km/h | 0.1° | 0.00 | 0.35 tour |
| +10 % | 2 % | 108 °/s | 83 m | -48.6° | 86 km/h | 0.0° | 0.00 | 0.39 tour |
| +12 % | 0 % | 108 °/s | 82 m | -47.8° | 85 km/h | 0.0° | 0.00 | 0.44 tour |

**Lecture du tableau de centrage** : le centrage commande la forme et la sortie de la vrille, comme le manuel de vol le décrit qualitativement, mais **il n'explique pas l'écart de descente**. **Reculer** le centre de gravité de 0 à 12 % de corde (jusqu'au foyer) aplatit à peine la vrille (89 → 82 m par tour, assiette −52° → −48°) et la ralentit (95 → 85 km/h indiqués), alors que la rotation reste de 108 à 110 °/s ; surtout, la sortie **s'allonge presque de moitié** (0,25 → 0,44 tour pour arrêter la rotation) : c'est le sens du danger d'un centrage arrière. Aucune valeur n'approche les ≈ 60 m par tour du manuel : l'écart de 89 m reste inexpliqué. **Avancer** de 2 % (marge 14 %) ne change presque rien ; à 4 % (marge 16 %) et au-delà **le planeur ne décroche plus** manche à fond (écoulement attaché 0,99, 109 à 110 km/h, rotation 29 à 36 °/s : un virage glissé, pas une vrille) : la gouverne n'a plus l'autorité d'amener l'aile au décrochage, c'est le mécanisme réel d'une limite avant de centrage. C'est très probablement la cause des anciennes lignes à 15 et 20 % de marge de l'étude précédente (mêmes vitesses de 106 à 117 km/h, assiette moyenne proche de 0 ; la fraction attachée n'y était pas mesurée) : des vols qui ne décrochaient pas, pas des vrilles instables. **Limites** : les décalages sont relatifs au centrage de **référence du modèle**, qui n'est pas un point connu de la plage réelle de l'ASK 21 : « 4 % en avant » ne se compare donc pas directement aux seuils en millimètres de l'annexe 2 (voir la comparaison ci-dessous) ; la marge statique de référence (12 %) est elle-même une estimation ; les inerties ne bougent pas.

**Entrée en vrille selon le centrage et l'inertie.** Même entrée que ci-dessus (520 kg), centrage déplacé (colonnes) et inerties mises à l'échelle (lignes) ; chaque case donne « vrille » avec la perte par tour, ou « pas de décrochage » quand l'écoulement reste attaché (spirale ou dérapage, pas de vrille).

| Inerties | +0 % | -2 % | -3 % | -4 % | -6 % | 
|---|---|---|---|---|---|
| ×0.6 | vrille, 97 m | vrille, 99 m | pas de décrochage | pas de décrochage | pas de décrochage | 
| ×1 | vrille, 89 m | vrille, 91 m | pas de décrochage | pas de décrochage | pas de décrochage | 
| ×1.6 | vrille, 81 m | vrille, 82 m | vrille, 83 m | pas de décrochage | pas de décrochage | 

**Comparaison à l'annexe 2 de la TN 4b** (essais USAF de 1989 sur l'ASK 21/TG-9, p. 11, lue le 18/12/2026) : « Spin entry is unlikely with the in-flight cg forward of 12.4 inches [315 mm]. In this case, entry attempts result in spirals or sideslips regardless of control input techniques. » ; avec inertie minimale (un pilote léger, sans lest de queue) des vrilles amorcées « aft of 13.0 inches [330 mm] » et entretenues « aft of 15.0 inches [381 mm] » ; avec deux pilotes et lest de queue, amorcées « aft of 12.5 inches [318 mm] » et entretenues « aft of only 13.5 inches [343 mm] » : « the tail weights cause the target cg where spins can be expected to move progressively more forward ». Le repère des pouces n'est pas précisé dans le passage ; **supposé** celui du TCDS, la limite d'entrée de 315 mm se trouve à 34 % de la plage certifiée depuis la limite avant (234 mm). **Ce qui concorde, qualitativement** : l'avancement du centrage supprime la vrille et la remplace par un vol attaché, glissé, sans décrochage (le manuel : « spirals or sideslips ») ; et l'inertie accrue repousse la limite vers l'avant, comme le dit le manuel des masses de queue : avec les inerties ×1,6 la vrille s'établit encore à −3 % de corde (83 m), alors qu'à ×1 et ×0,6 elle disparaît dès −3 % (pas de pas plus fin que 1 % de corde essayé, donc l'écart de seuil est de 1 point au plus) ; **ce qui ne se compare pas** : le modèle ne décroche plus parce que la gouverne perd l'autorité d'atteindre l'incidence de décrochage, alors que le manuel parle d'entrées qui décrochent mais ne s'établissent pas en vrille (deux mécanismes différents) ; la position du centrage de référence du modèle dans la plage est inconnue, donc aucun seuil du modèle ne se convertit en millimètres. Aucun recalage.

### Bilan des forces en vrille établie (étude)

| Masse | Vitesse vraie | Vitesse de chute | Incidence moyenne | Dérapage moyen | CN équivalent (m g / q S) |
|---|---|---|---|---|---|
| 470 kg | 27.3 m/s | 25.5 m/s | 34° | -13° | 0.68 |
| 520 kg | 28.9 m/s | 27.2 m/s | 34° | -13° | 0.67 |
| 600 kg | 31.2 m/s | 29.8 m/s | 34° | -12° | 0.66 |

**Lecture du bilan** : en vrille établie le modèle vole à une incidence de 34°, en dérapage de −13°, à 29 m/s de vitesse vraie (520 kg) et chute à 27 m/s ; la force normale équivalente est `m g / (q S)` = 0,67 (indépendante de la masse : la vitesse s'ajuste). Ce qu'on peut en dire **sans** données d'essai : le modèle n'est pas hors de la dispersion des références publiées pour les biplaces. Les « perte par tour » citées par le doc 23 vont de 60 m (annexe 2 de la TN 4b, ASK 21 seul, plage 46 à 79 m) à 100 m (Twin Astir), 101 m (Puchatek), 119 m (Blanik en double) et ≈ 122 m (article d'instructeur de G. Gertsen : 100 ft/s × 4 s par tour), soit 89 m pour le modèle contre une médiane de 101 m pour les cinq autres biplaces (Blanik solo 79 m compris) ; la vitesse de chute du modèle (27 m/s) est sous les 30 m/s de Gertsen, du Twin Astir (30,5 à 33,3) et du Blanik en double (34,0), au-dessus de celle du Blanik en solo (22,6) et de l'ASK 21 de l'annexe (13 à 24, déduite d'une perte par tour et d'une durée de tour). **La cible ≤ 79 m est celle de l'ASK 21 seul, la plus basse des six : elle n'est pas une mesure du modèle contre une référence unique et concordante.** Cela n'établit pas que le modèle est juste : l'annexe 2 de la TN 4b est la source propre à l'avion et donne 46 à 79 m ; le modèle la dépasse de 13 %. Aucun recalage n'est fait.

Même entrée (`plate_cd90` 1,6, `post_stall_drop` 0,15, centrage de référence), avec la **masse** variable : 440 kg (un pilote léger, avant seul) à 600 kg (masse maximale du TCDS) ; la TN 4b ne donne pas la masse de ses essais de vrille.

| Masse | Rotation | Perte par tour | Assiette | Vitesse indiquée | Oscillation | Sortie |
|---|---|---|---|---|---|---|
| 440 kg | 104 °/s | 85 m | -50.4° | 86 km/h | 0.1° | 0.28 tour |
| 470 kg | 106 °/s | 86 m | -51.0° | 89 km/h | 0.1° | 0.27 tour |
| 520 kg | 110 °/s | 89 m | -51.8° | 95 km/h | 0.4° | 0.25 tour |
| 560 kg | 113 °/s | 91 m | -52.3° | 99 km/h | 0.4° | 0.24 tour |
| 600 kg | 115 °/s | 93 m | -52.8° | 103 km/h | 0.6° | 0.24 tour |

**Lecture du tableau de masse** : la masse **n'est pas le levier** : de 440 à 600 kg la perte par tour ne varie que de 85 à 93 m (exposant d'environ 0,3 sur la masse), la rotation de 104 à 115 °/s, la sortie reste à un quart de tour. Même à la masse la plus faible aucune valeur n'entre dans la plage 46 à 79 m. Le doc 23 rapporte pour le Blanik (un seul planeur, solo contre double) une perte multipliée par 1,5 pour une masse multipliée par 1,22 (exposant 2,1) : le modèle ne reproduit pas cette sensibilité, **mais ce point unique mêle masse et centrage** (le double change aussi le centrage), donc il ne démontre pas un défaut du modèle. Reste vrai : la perte par tour de la vrille établie est dans le modèle presque indépendante de la masse, de `plate_cd90`, de `post_stall_drop` et du centrage ; elle bouge avec les inerties (×0,6 à ×1,6 : 97 à 81 m) et le moment piqueur (79 m à ×0,55), qui changent aussi la forme de la vrille.
