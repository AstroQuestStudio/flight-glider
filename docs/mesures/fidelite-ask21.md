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
| 470 kg | sortis | 68 km/h | 57.5 km/h | 65.6 km/h | -2.4 km/h |
| 600 kg | sortis | 77 km/h | 65.0 km/h | 73.7 km/h | -3.3 km/h |

**Seuil écrit avant la mesure** : écart ≤ 5 km/h aux deux masses. **Résultat** : pire écart 4.7 km/h → atteint.

## Piqué à 45° aérofreins sortis (manuel de vol)

Source : manuel de vol de l'ASK 21, TN 4b, § IV.7 : en piqué à 45° aérofreins sortis, la vitesse reste sous VNE = 280 km/h et atteint 232 km/h à 600 kg.

Méthode : lancé à 100 km/h à 3 000 m, assiette tenue à −45° par un régulateur sur la profondeur pendant 40 s, aérofreins à fond ; vitesse équivalente moyenne sur les 5 dernières secondes. **Limites** : le manuel ne dit ni l'altitude ni l'indication (indiquée ou vraie) de ses 232 km/h, ni si la vitesse était stabilisée ; le régulateur est le mien.

**⚠ Ligne calibrée, pas validée** : la traînée des aérofreins (`cd_brake` = 0,080) a été ajustée sur ce point précis (avant : 0,031, soit 311 km/h, +34 % et au-delà de VNE). L'accord à 600 kg est donc obtenu par construction ; seules les lignes 520 et 470 kg (sous VNE, plus lentes) et le décrochage aérofreins sortis sont des contrôles indépendants. À 100 km/h aérofreins à fond, la finesse du modèle est maintenant ≈ 6 : plausible mais NON VÉRIFIÉ (le manuel extrait ne donne pas la pente d'approche).

| Masse | Manuel | Modèle | Écart | Assiette tenue | Accélération résiduelle |
|---|---|---|---|---|---|
| 600 kg | 232 km/h | 232 km/h | -0.0 % | -45.0° | +0.01 m/s² |
| 520 kg | (non donné) | 216 km/h | — | -45.0° | +0.00 m/s² |
| 470 kg | (non donné) | 205 km/h | — | -45.0° | -0.00 m/s² |

**Seuil écrit avant la mesure** : écart ≤ 10 % à 600 kg et vitesse < VNE aux trois masses. **Résultat** : pire écart 0.0 % ; sous VNE : oui → atteint.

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

## Finesse aérofreins sortis (borne réglementaire)

Source : le manuel de navigabilité canadien (chapitre 522, sous-chapitre B, planeurs) exige une pente de descente **pas plus plate que 1:7 à 1,3·Vso, aérofreins sortis, à la masse maximale** ; le CS-22.75 de l'AESA contient la même exigence d'après une publication secondaire (texte exact du CS-22.75 non relu). **C'est une borne que tout planeur certifié respecte, pas la finesse de l'ASK 21** : on vérifie seulement que le modèle n'est pas trop plat. Méthode : 600 kg, 1,3 × 77 km/h (Vso avec aérofreins du manuel) ≈ 100 km/h, régulateur d'assiette, mesure sur 15 s après 45 s.

| Vitesse (1,3·Vso avec Vso …) | Exigence | Modèle (finesse, chute) | Verdict |
|---|---|---|---|
| 96 km/h (Vso 74 km/h, sans aérofreins) | ≤ 7 | 7.6 (3.8 m/s) | **NON atteint** |
| 100 km/h (Vso 77 km/h, avec aérofreins) | ≤ 7 | 7.3 (4.0 m/s) | **NON atteint** |
| 105 km/h (Vso 81 km/h, hypothèse haute sans source) | ≤ 7 | 7.0 (4.3 m/s) | **NON atteint** |

**Lecture** : à la masse maximale, le modèle donne une finesse de 7,0 à 7,6 selon le choix de Vso, soit jusqu'à 9 % plus plat que la borne de 7. Un ASK 21 certifié la respecte par construction : le modèle a donc probablement des aérofreins un peu trop peu efficaces à ces vitesses (la traînée des aérofreins est calée sur le seul point du piqué à 45° à 232 km/h, voir plus haut ; à basse vitesse la finesse dépend aussi de `cl_brake`, la perte de portance). **Aucun recalage** : une exigence minimale ne donne pas de valeur cible, et deux contraintes (piqué à 232 km/h et finesse à 100 km/h) sur la même paire de paramètres demandent une vraie source constructeur. **Limites** : une borne supérieure, donc un modèle bien plus pentu la passerait aussi ; la valeur réelle de l'ASK 21 n'est pas connue (aucune donnée trouvée, la TN 4b n'en contient pas) ; texte exact du CS-22.75 non relu ; la mesure est stabilisée sur 15 s avec un régulateur d'assiette, à 2 500 m.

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
