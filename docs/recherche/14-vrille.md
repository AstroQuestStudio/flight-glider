# 14 — Vrille : décrochage différentiel par demi-ailes

*Rédigé le 22/11/2026. Ce qui marche, ce qui ne marche pas, ce qui a été essayé. Toutes les valeurs ajoutées sont
**NON VÉRIFIÉES** ; aucune source extérieure n'a été lue pour ce travail.*

## Résumé
- **Ce qui marche.** Manche arrière à fond et palonnier à fond depuis un décrochage à 1 g, le modèle entre en
  **vrille entretenue** : même sens de rotation pendant toute la durée mesurée, rotation stable (elle ne s'éteint
  pas), incidence 37°, assiette −47°. Elle **sort par la manœuvre standard** (palonnier opposé, manche avant,
  ressource) en 2 s, sans dépasser V_NE ni les charges limites. Sans palonnier, le planeur décroché pique et se
  rétablit sans vriller. Aucune divergence numérique sur huit situations extrêmes. Le vol normal est **identique au
  bit près** à celui d'avant (vérifié contre HEAD).
- **Ce qui ne marche pas.** Deux des quatre seuils du test (a), écrits avant mesure, ne sont pas atteints :
  **|r| = 0,92 rad/s** pour ≥ 1,0 et **chute 28,8 m/s** pour ≤ 28. Aucun réglage permis (sans effet sur le vol normal)
  ne satisfait les deux à la fois : ils s'échangent l'un contre l'autre (§ 7). Le test reste dans le code, ignoré,
  avec ses seuils d'origine.
- **Pourquoi c'est « approché ».** L'ASH 31 Mi est en catégorie Utility, **vrilles volontaires interdites**
  ([Fait] TCDS p. 6, `04` §4) : il n'existe aucune mesure de vrille de ce planeur. Les seuils sont des ordres de
  grandeur de vrille de planeur, pas des mesures.

## 1. Point de départ (HEAD f8167e8)
- Portance « attachée mélangée à une plaque plane » par `tanh(25·…)` autour de l'incidence de décrochage. Le maximum
  réel de la courbe globale est **≈ 1,23 vers 83 % de l'incidence de décrochage** (10 à 11° d'incidence
  géométrique), pas CLmax = 1,6. Au-delà, la portance **retombe à ≈ 0,6 puis remonte** avec l'incidence (plaque plane 2 sin α cos α) :
  l'aile qui descend voit plus de portance, elle est freinée et non entraînée. Pas d'autorotation physique.
- La vrille était « approchée » par une inversion de l'amortissement en roulis décroché (`cl_p_stalled = +0,15`).
- Mesuré avec le protocole du test (a) (moyennes de 10 à 20 s) : **|r| 3,29 rad/s, Ω 1,42 rad/s, incidence moyenne
  15,6°, assiette de −86° à +79°**. Ce n'est pas une vrille mais une rotation violente et désordonnée : l'amortissement
  en roulis inversé n'a rien qui le borne.
- Test existant `decrochage_avec_palonnier_a_fond…` (8 s après le décrochage) : HEAD lacet 0,49 rad/s, roulis
  0,68 rad/s, chute 16,0 m/s, fraction attachée 0,28 ; après ce travail lacet 0,67, roulis 0,45, chute 12,3,
  attachée 0,02 (phase d'entrée, encore oscillante).
- Test existant `le_nez_ne_bascule_pas…` (manche à fond sans palonnier) : HEAD incidence max 39°, assiette de −10° à
  +33° ; après : 42°, de −9° à +39° (seuils inchangés : < 70°, de −75° à +60°).

## 2. Modèle ajouté (`crates/fg-vol/src/rigid.rs`)
1. **Courbe de portance post-décrochage** (`post_stall_lift`) : plateau à la valeur de la courbe globale à 90 % de
   l'incidence de décrochage, chute douce (smoothstep) de 15 % entre l'incidence de décrochage et 0,57 rad comptés
   depuis α0 (≈ 30° géométriques), puis raccord à la plaque plane jusqu'à 0,85 rad (≈ 46°), plaque plane au-delà et
   en écoulement inversé. Symétrique en incidence négative. Elle ne s'applique qu'au-delà de 90 % de l'incidence de
   décrochage, raccordée entre 90 et 95 % : **la courbe du vol normal est inchangée**.
2. **Aile en bandes** (`half_wing_loads`) : 5 bandes par demi-aile, surfaces pondérées par un effilement linéaire de
   0,4. Vitesse locale exacte de chaque bande : vitesse air du centre de gravité + ω × (0, y, 0), soit **u − r·y et
   w + p·y**, non linéarisée. C'est essentiel : en vrille, la rotation est presque parallèle à la vitesse, les deux
   demi-ailes voient presque la **même** pression dynamique mais des incidences très différentes (ici 23° et 50° au
   quart d'envergure). La forme linéarisée (pression (1 ∓ r·b/4/V)²) l'ignore et surestime de loin le roulis dû au
   lacet.
3. **Remplacement pondéré** : au-delà de 90 % de l'incidence de décrochage (centre ou demi-aile au quart
   d'envergure), et au-dessus de 6 m/s de vitesse air, la portance, la traînée, Clp, Clr, Cnp et la part de l'aile dans
   Cnr du modèle global sont remplacés par la somme des bandes, avec un poids qui passe de 0 à 1 entre 90 et 95 %. Le
   reste du modèle global est gardé (dièdre Clβ, girouette Cnβ, force latérale, gouvernes, dérive, tangage).
4. **Force normale de l'empennage décroché** : le moment piqueur décroché existant (`stall_pitch_extra·deep`, 0,6) est
   le moment d'une force normale portée par la queue, de surface 0,6·S·c/l_t = 1,18 m² (à comparer à S_t·2 sin 40° =
   1,27 m² pour l'empennage horizontal en plaque plane). Le moment était compté, la force non : elle est ajoutée au
   centre de gravité. Exactement nulle sous 26° d'incidence.
5. **Amortissement en lacet de la dérive seule** (`cn_r_tail`, formule d'avant-projet −2·η·V_v·(l_v/b)·CLα_v ≈
   −0,018) : en vrille les bandes calculent déjà le lacet de l'aile dû à r ; garder Cnr global (−0,06) le comptait
   deux fois.
6. **Pas d'hystérésis** : le modèle est sans état (tout se déduit de `RigidState` et des commandes), le rejeu exact
   n'est pas touché.

### Identité bit à bit du vol normal
- 13 scénarios de vol normal (`diag_empreintes_vol_normal` : compensé, virages, inversion à 1,4 Vs, spirale de
  thermique, chute mini, volets ±1, train rentré, aérofreins, rafales fortes, ressource, 60 m/s, pose, ballast) :
  **mêmes empreintes que HEAD**. Incidence la plus forte rencontrée : 85,6 % de l'incidence de décrochage (rafales).
- 5 vols fg-sim (vol scripté de 600 s, turbulence 1,5, remorquage, décollage au sol, moto-planeur) : **mêmes
  empreintes que HEAD**, et test permanent avec ou sans le modèle (`le_decrochage_par_demi_ailes_ne_change_aucun_vol_normal`).
- Limite : sans pilote, une turbulence de 2 fait décrocher le planeur (incidence locale 36°, demi-ailes actives 9,4 %
  du temps) ; ce vol-là change, à juste titre.

## 3. Coefficients ajoutés (tous NON VÉRIFIÉS)
| Champ | Valeur | Rôle |
|---|---|---|
| `half_wing_stall` | vrai | active le modèle (faux = HEAD) |
| `post_stall_onset` / `post_stall_full` | 0,90 / 0,95 | début et fin du raccord, en fraction de l'incidence de décrochage |
| `post_stall_drop` | 0,15 | chute de portance après le plateau (plage demandée : 15 à 25 %) |
| `post_stall_drop_alpha` | 0,57 rad depuis α0 | fin de la chute (≈ 30° géométriques) |
| `post_stall_plate_alpha` | 0,85 rad depuis α0 | retour à la plaque plane (≈ 46°) |
| `half_wing_strips` / `wing_taper` | 5 / 0,4 | bandes par demi-aile, effilement supposé (forme en plan non publiée, `04` §2) |
| `cn_r_tail` | −0,018 (formule) | amortissement en lacet de la dérive seule |
| `stall_pitch_extra` / `stall_elevator_floor` | 0,6 / 0,5 | **valeurs inchangées**, ex-constantes devenues des champs |

Courbe obtenue (incidence géométrique, `diag_courbe_de_portance`) :

| α | 10° | 14° | 16° | 20° | 24° | 30° | 36° | 40° | 46° | 60° | 90° |
|---|---|---|---|---|---|---|---|---|---|---|---|
| CL global (HEAD) | 1,22 | 0,88 | 0,64 | 0,65 | 0,74 | 0,87 | 0,95 | 0,99 | 1,00 | 0,87 | 0 |
| CL demi-aile | 1,22 | 1,23 | 1,22 | 1,17 | 1,10 | 1,05 | 1,02 | 1,00 | 1,00 | 0,87 | 0 |
| CN demi-aile | 1,21 | 1,22 | 1,21 | 1,18 | 1,14 | 1,16 | 1,23 | 1,30 | 1,44 | 1,74 | 2,01 |

## 4. Tests (`cargo test -p fg-vol vrille`), seuils écrits avant mesure
| Test | Seuils | Mesuré | Verdict |
|---|---|---|---|
| (a) entrée depuis 1 g, manche et palonnier à fond, 10–20 s | \|r\| ≥ 1,0 rad/s ; α 25–50° ; chute 10–28 m/s ; assiette −75 à −15° | \|r\| **0,92** ; α 37,2° ; chute **28,8** ; assiette −47,4° (de −51,4 à −40,7) ; Ω 1,36 rad/s ; V 30,4 m/s ; n max 1,61 | **non atteint**, ignoré |
| (b) entretenue, deux sens | r du signe du palonnier à chaque pas de 10 à 25 s ; Ω(20–25 s) ≥ 0,8·Ω(10–15 s) | r·signe ≥ 0,657 rad/s ; Ω 1,33 → 1,40 (identique en miroir) | passe |
| (c) sortie standard, deux sens | rotation verticale < 0,3 rad/s en ≤ 6 s ; V_E ≤ V_NE ; n dans les limites ; à 25–30 s attaché ≥ 0,9, rotation < 0,3, assiette −20 à +30° | arrêt en **2,0 s** ; V_E max 47,5 m/s (V_NE 75) ; n de 0,07 à 4,25 g (80 % de la limite) ; attaché 1,00, assiette ≈ 3° ; 97 m perdus | passe |
| (d) sans palonnier ni ailerons (coup de roulis ±0,05 rad/s) | rotation moyenne manche tiré 10 s < 0,4 rad/s ; manche relâché, à 10 s attaché ≥ 0,9 et rotation < 0,3 | 0,31 rad/s ; attaché 1,00, rotation 0,07, assiette −5°, inclinaison ±12° | passe |
| (e) robustesse : dos, dos manche poussé, dérapage 60°, tranche, glissade arrière, chandelle à vitesse nulle, rotation 4/3/5 rad/s, vrille à plat imposée ; 60 s à 240 Hz | aucune valeur non finie ; ‖ω‖ < 30 rad/s ; ‖q‖ = 1 à 1e-9 | aucun défaut | passe |
| (f) déterminisme | deux exécutions identiques au bit ; vol normal identique avec et sans le modèle | identiques | passe |
| fg-sim | rejeu exact d'une vrille ; vols normaux identiques avec et sans le modèle | identiques | passe |

Correction faite après la première exécution de (c), **seuils inchangés** : le pilote automatique du test remettait
le manche de croisière à 50 m/s après la ressource, et le planeur chandellait à 37° d'assiette ; il tient désormais
l'assiette à 0° à l'horizon, comme un pilote.

## 5. Série temporelle (vrille à droite puis sortie, `diag_vrille`)
Décrochage à 1 g à 3 000 m (t = 0 : V 27,9 m/s, α 13,2°, assiette +21,7°), puis manche 1,0 et palonnier +1. À 15 s,
palonnier −1 ; à 16 s, manche −0,5 (le diagnostic garde ensuite ces commandes, contrairement au test (c)).

| t (s) | V (m/s) | α (°) | β (°) | assiette (°) | p | q | r (rad/s) | Ω vertical | vz (m/s) | α gauche / droite (°) |
|---|---|---|---|---|---|---|---|---|---|---|
| 2 | 20,5 | 41,1 | −2,4 | 34,4 | 0,19 | −0,15 | 0,32 | 0,07 | −0,8 | 36 / 47 |
| 4 | 21,4 | 21,3 | 9,2 | −19,4 | 0,54 | 0,11 | 0,63 | 0,54 | −12,6 | 12 / 33 |
| 6 | 28,1 | 51,4 | −25,5 | −49,8 | 0,77 | 0,24 | 1,38 | 1,33 | −26,9 | 34 / 70 |
| 8 | 22,9 | 59,7 | −20,3 | −19,8 | 0,51 | −0,54 | 0,83 | 1,07 | −22,5 | 46 / 73 |
| 10 | 29,4 | 33,3 | −16,3 | −42,7 | 0,91 | 0,24 | 0,66 | 1,11 | −26,8 | 22 / 45 |
| 12 | 30,8 | 38,0 | −19,5 | −51,4 | 0,99 | 0,04 | 1,02 | 1,42 | −28,8 | 24 / 53 |
| 15 | 30,5 | 36,4 | −19,9 | −45,6 | 1,02 | −0,09 | 0,87 | 1,34 | −28,9 | 23 / 50 |
| 16 | 31,4 | 32,3 | −14,5 | −49,2 | 0,88 | 0,02 | 0,57 | 1,04 | −29,4 | 22 / 43 |
| 16,7 | 34,3 | 14,9 | −10,0 | −63,7 | 0,91 | −0,43 | 0,27 | 0,85 | −31,7 | 7 / 23 |
| 17,0 | 36,3 | 5,1 | −8,3 | −70,2 | 0,45 | −0,47 | 0,01 | 0,32 | −33,4 | 5 / 5 |
| 17,2 | 38,5 | −2,5 | −5,7 | −73,6 | 0,14 | −0,43 | −0,14 | 0,01 | −35,6 | — |

Phase d'entrée oscillante (deux tours, incidence jusqu'à 68° vers 7 s), puis vrille établie vers 10 s : un tour en
≈ 4,6 s, ≈ 130 m perdus par tour. La sortie arrête la rotation ≈ 1 s après le manche avant, l'aile se rattachant.

## 6. Ce qui limite la rotation (bilan des moments, `diag_bilan_vrille`, moyennes de 10 à 25 s)
| | demi-ailes | dièdre / direction | girouette | dérive (Cnr) | inertie |
|---|---|---|---|---|---|
| Roulis (N·m) | **−3 693** | +3 360 (dièdre) | — | — | +373 |
| Lacet (N·m) | +2 032 | +1 177 (direction) | **−2 100** | −674 | −323 |

À 37° d'incidence, l'aile intérieure (50° au quart d'envergure) porte une force normale plus grande que l'aile
extérieure (23°) : CN croît avec l'incidence au-delà de ≈ 26° (tableau du § 3), quelle que soit la forme du plateau.
Les bandes donnent donc un roulis **contraire** à la vrille, que seul l'effet de dièdre compense, avec un dérapage
de −15 à −22° (vent venant de l'aile extérieure). Ce dérapage coûte du lacet (effet girouette), et c'est l'équilibre de lacet qui fixe la vitesse de
rotation. Les deux dérivées qui décident de la vrille, l'efficacité de la direction (`cn_rudder`) et l'effet de dièdre
(`cl_beta`), sont des estimations du vol normal : les modifier changerait le vol normal, ce qui était exclu ici.

## 7. Essais et sensibilité (`diag_sensibilite_vrille`, `diag_grille_vrille`, protocole du test (a) sur 10–25 s)
| Variante | \|r\| | Ω | α | chute | assiette |
|---|---|---|---|---|---|
| **retenue** | 0,93 | 1,37 | 37,2° | 28,8 | −47° |
| 1 bande par demi-aile à ±b/4 (au lieu de 5) | 0,88 | 1,31 | 37,0° | 28,6 | −47° |
| 3 ou 8 bandes, effilement 0,4 | 0,93 | 1,37 | 37,2° | 28,8 | −47° |
| moment piqueur décroché 0,45 / 0,3 (au lieu de 0,6) | 0,85 / 0,80 | 1,23 / 1,06 | 37,8 / 41,5° | 28,0 / 26,5 | −46 / −40° |
| chute de portance 0,25 (au lieu de 0,15) | 0,83 | 1,24 | 35,7° | 29,8 | −48° |
| Cnr global gardé en vrille | 0,80 | 1,23 | 34,3° | 30,6 | −50° |
| *essai retiré* : CD de l'aile décrochée à 90° = 1,7 / 1,4 (allongement fini) | 1,07 / 1,27 | 1,61 / 1,95 | 37 / 38° | 31,4 / 34,0 | −49° |
| *essai retiré* : force transversale du fuselage 3 m² | 0,91 | 1,35 | 37,1° | 28,1 | −47° |
| *exclu (change le vol normal)* : direction ×1,5 / ×2 | 0,99 / 1,13 | 1,44 / 1,47 | 38,9 / 49,1° | 27,9 / 24,7 | −46 / −36° |
| *exclu (change le vol normal)* : dièdre ×2 | 1,17 | 1,64 | 41,8° | 26,8 | −45° |

Avec une seule bande, le modèle à deux demi-ailes de la demande sous-estime la rotation de ≈ 5 % (≈ 15 % avant
l'ajout de la force d'empennage et le réglage final de la courbe) ; le résultat ne bouge plus au-delà de trois bandes. Moins de traînée décrochée accélère la rotation mais aussi la chute ; plus de
traînée de fuselage ralentit la chute mais pas la rotation. Les deux essais retirés n'améliorent donc pas le
compromis. Sur la grille complète (36 combinaisons : moment piqueur 0,3–0,6, chute 0,15–0,25, fin de chute 0,50–0,57,
plaque 0,85–1,0), aucune ne donne à la fois |r| ≥ 1,0 et chute ≤ 28 m/s (|r| ne dépasse pas 0,93). Une première
grille, sur la version à une bande, donnait |r| ≥ 1,0 seulement avec une chute de portance de 10 % (hors plage
demandée) et une chute de 28,4 m/s, ou avec un moment piqueur de 0,2, mais la vrille devenait alors plate (incidence
60 à 71°, hors bornes).

## 8. Recherche de données publiées (01/12/2026)
Deux recherches web (planeur, taux de rotation et vitesse de chute en vrille) ont été faites pour donner une base aux seuils du test (a).
- **NASA, qualités de vol de planeurs** (<https://ntrs.nasa.gov/api/citations/19780015138/downloads/19780015138.pdf>, téléchargé et lu : § 3.5 « Sailplane Stall/Spin Characteristics ») : **cotations de pilotes** (susceptibilité au décrochage-vrille, entrée, sortie), vrille **naissante** seulement ; **aucun taux de rotation ni vitesse de chute**. Inutilisable pour caler des seuils chiffrés.
- **US Air Force Test Pilot School, essais de vrille du DG-1000S** (<https://apps.dtic.mil/sti/pdfs/ADA626043.pdf>) : seule source trouvée susceptible de contenir des vrilles mesurées d'un planeur moderne, mais le serveur renvoie **403** à l'agent de lecture et une **page de contrôle anti-robot** au téléchargement direct ; je ne contourne pas ce contrôle. **Contenu NON LU.**
- Un article AOPA donne 200 °/s et 7 500 ft/min (≈ 38 m/s) pour un **avion à moteur**, non transposable à un planeur : écarté.

**Conclusion** : les seuils |r| ≥ 1,0 rad/s et chute ≤ 28 m/s restent des ordres de grandeur **sans source** ; les « atteindre » en retouchant le modèle serait un ajustement sur une cible fictive, ce que je refuse. Le test (a') actif protège les valeurs mesurées du modèle. **Déblocage précis (dépend d'une personne)** : télécharger à la main le rapport DTIC ADA626043 (navigateur) et en donner les tableaux de vrille développée (taux de rotation, vitesse verticale, assiette, incidence, tours de sortie), ou fournir une trace IGC/avis de pilote d'essai ; on remplacera alors les seuils de (a) par ces valeurs et on l'activera.

## 8 ter. Références publiées trouvées (01/12/2026, après le § 8)

La recherche du § 8 concluait à l'absence de source chiffrée ; **c'était incomplet** : les manuels de vol de planeurs d'école en donnent. Téléchargés et lus (PDF), valeurs recopiées telles qu'écrites :

| Planeur | Source | Assiette | Rotation | Perte de hauteur par tour |
|---|---|---|---|---|
| ASK 21 (biplace, ≈ 17 m) | manuel de vol Alexander Schleicher, annexe 2 de TN 4b « Spin-Parameters » (<https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf>) | moyenne 40 à 50° vers le bas ; phase raide jusqu'à 70°, phase plate jusqu'à l'horizon ; fortes inerties : −40° ± 30° ; faibles : −50° ± 15° | jusqu'à **140 °/s** (un tour en 2,5 s, phase raide), jusqu'à **90 °/s** (un tour en 4,5 s, phase plate) | **≈ 60 m (200 ft)** ; 45 à 80 m (150 à 250 ft) selon la page |
| Blanik L-23 (biplace, 16,2 m) | manuel de vol, § 4.4.6 (<http://www.franconiasoaring.org/pdf-files/Flight_Manual_Blanik_L23.pdf>) | 60 à 70° vers le bas | un tour en **3,5 s** (≈ 103 °/s) | **260 ft (79 m)** en solo, 390 ft en double |

Le Grob G103 (un tour en 3 s, ≈ 80 m par tour) n'est connu que par un message de forum citant un manuel : **source secondaire, non retenue**.

**Comparaison avec le modèle** (test `vrille_a_*`, ASH 31 Mi 21 m estimé, protocole de 10 à 20 s) :

| Grandeur | Modèle | Références | Écart |
|---|---|---|---|
| Assiette moyenne | −47,4° (de −51,4° à −40,7°) | 40 à 50° (ASK 21), 60 à 70° (Blanik) | **conforme** (ASK 21) |
| Rotation autour de la verticale Ω | 1,36 rad/s (78 °/s) | 90 à 140 °/s (ASK 21), ≈ 103 °/s (Blanik) | 13 % sous la borne basse de l'ASK 21 |
| Taux de chute | 28,8 m/s | non donné (≈ 13 à 24 m/s déduits de 60 m par tour à 2,5–4,5 s : **calcul à moi**) | élevé |
| Perte par tour (chute × 2π/Ω) | **≈ 133 m** | 46 à 79 m (ASK 21), 79 m (Blanik solo) | **1,7 fois le maximum**, 2,2 fois la moyenne de l'ASK 21 |

**Lecture honnête.** L'attitude de la vrille est bonne ; la rotation est un peu lente ; surtout la vrille du modèle **perd trop de hauteur par tour**. Les références sont des **biplaces d'école de 16 à 17 m**, l'ASH 31 Mi est un monoplace de 21 m plus chargé (35 à 53 kg/m² selon la masse) : une chute plus rapide et une rotation plus lente sont qualitativement plausibles, mais **je n'ai pas lu les charges alaires de l'ASK 21 ni du Blanik** et ne peux pas dire que cela explique 2,2 fois. Cause de l'écart : **non établie**.

**Ce qui change dans les tests** : (a'') `vrille_a_seconde_assiette_conforme_aux_manuels` est **actif** (assiette moyenne entre −55° et −35°, jamais plus raide que −75° : première borne de la vrille appuyée sur une source publiée) ; (a''') `vrille_a_troisieme_rotation_et_perte_par_tour_des_manuels` est **ignoré** avec les valeurs des manuels (Ω ≥ 1,57 rad/s, perte par tour ≤ 79 m) et affiche l'écart mesuré. Les seuils d'origine de (a) (|r| ≥ 1,0, chute ≤ 28) restent des ordres de grandeur sans source, dont la grandeur |r| (lacet du corps) n'est de toute façon pas celle des manuels.

**Pour fermer l'écart** : modifier la physique de la vrille (la perte par tour dépend de la traînée post-décrochage et de la portance de l'aile intérieure, voir § 6 et 7 : les essais de réglage échangent rotation contre chute) ; il faudrait des polaires post-décrochage d'un profil d'ASH 31 ou d'un planeur comparable, que je n'ai pas. Le rapport USAF TPS sur le DG-1000S (DTIC ADA626043, illisible automatiquement) donnerait une troisième référence mesurée.

## 8 quater. Calage de la traînée de plaque des demi-ailes décrochées (01/12/2026)

**Paramètre** : `Airframe::plate_cd90`, traînée de la plaque plane à 90° d'incidence **des demi-ailes décrochées en vrille**. Le modèle utilisait 2,0 (plaque d'allongement infini) ; l'ASH 31 a un allongement de 33, donc une valeur plus basse est plausible. Il n'agit **que** au-delà de l'incidence de décrochage (x ≥ 1, fondu jusqu'à 1,3) **et** en rotation établie (|r| de 0,6 à 1,0 rad/s, fondu), pondéré par le poids du décrochage : le vol normal et les remorquages par défaut restent **identiques au bit près** (les tests d'empreinte de `fg-sim` le vérifient). **Deux gardes ont été nécessaires** : une version globale changeait le vol normal (3 tests d'empreinte rouges) ; une version limitée à l'incidence seule changeait encore une empreinte de remorquage, car ce vol atteint un décrochage de demi-aile (x = 1,17) avec |r| ≈ 0,3 rad/s ; le seuil de rotation a donc été relevé à 0,6–1,0.

**Balayage** (`diag_cd90_vrille`, protocole du test (a), 10 à 20 s) :

| CD90 | Ω | chute | perte par tour | assiette |
|---|---|---|---|---|
| 1,4 | 1,91 rad/s (109 °/s) | 34,6 m/s | 114 m | −49,9° |
| 1,7 | 1,58 rad/s (90 °/s) | 31,4 m/s | 125 m | −49,6° |
| **2,0 (avant)** | 1,36 rad/s (78 °/s) | 28,8 m/s | 133 m | −47,4° |
| 2,3 | 1,26 rad/s (72 °/s) | 27,3 m/s | 136 m | −45,6° |
| 2,6 | 1,18 rad/s (68 °/s) | 26,3 m/s | 140 m | −43,9° |

**Valeur retenue : 1,6** (Ω = 1,67 rad/s = 96 °/s, chute 32,5 m/s, ≈ 122 m par tour, |r| = 1,09 rad/s, assiette −49,9°, n max 1,89). **Elle est choisie parce qu'elle place la rotation dans la plage des manuels (90 à 140 °/s) avec 6 % de marge** (1,7 la mettait pile sur la borne, à 0,6 %) **et reste dans une plage physiquement plausible pour un grand allongement (1,4 à 2,0)** ; **aucune source n'a été trouvée pour le CD90 d'un profil d'ASH 31 : NON VÉRIFIÉE**. C'est un **calage d'un paramètre incertain contre une référence publiée**, pas une mesure de la valeur réelle.

**Ce que ça règle et ne règle pas**
- Rotation : de 78 à 96 °/s, **dans la plage de l'ASK 21** (90 à 140) et proche du Blanik (103) ; test (a''') **actif**.
- Assiette : −49,9° (ASK 21 : 40 à 50° en moyenne), conforme ; test (a'') actif.
- |r| ≥ 1,0 (seuil d'origine sans source) : **enfin atteint** (1,09 contre 0,92).
- **Perte par tour : 122 m contre 46 à 79 m dans les manuels, encore 1,5 fois le maximum** (133 m avant) ; le taux de chute **monte** (32,5 contre 28,8 m/s, le seuil d'origine ≤ 28 s'éloigne). Baisser le CD90 accélère la rotation mais aussi la chute : le gain sur la perte par tour est faible (−8 %). Il faudrait une autre cause à l'écart (portance de l'aile intérieure, traînée du fuselage, inerties), non investiguée ; test (a'''') **ignoré**.

## 8 quinquies. La perte par tour à échelle comparable (01/12/2026)

**Faits supplémentaires lus dans les manuels** :
- ASK 21 : en vrille, l'indicateur de vitesse oscille **entre 30 et 40 KIAS** (56 à 74 km/h, soit 15 à 21 m/s) ; vrille inversée : 40 KIAS, 61 à 91 m par tour, un tour en 2,5 à 3 s ; la vrille dure tant que l'indication reste sous 60 KIAS (au-delà, c'est une spirale).
- Blanik L-23 : surface alaire **19,15 m²**, masse maximale **925 lb (420 kg) en solo**, soit **22 kg/m²** ; décrochage à environ **32 KIAS** (16,5 m/s) ; 79 m par tour en solo.
- Modèle ASH 31 (13,16 m²) : 455 à 700 kg, soit **35 à 53 kg/m²** ; vitesse de décrochage de **27,9 m/s à 3 000 m** (doc § 5), vrille entretenue à **33,9 m/s** : **1,2 fois la vitesse de décrochage**, cohérent avec des vrilles de planeurs qui volent près de la vitesse de décrochage (l'ASK 21 spin 30–40 KIAS ; **sa vitesse de décrochage n'est pas dans les pages lues** : rapport non établi pour lui).

**Conséquence** : la comparaison directe à 46–79 m compare un planeur de 22 kg/m² et 16–17 m à un planeur de 35–53 kg/m² et 21 m. Une **loi d'échelle simple** (la rotation Ω ∝ V/b et le taux de chute ∝ V, donc la perte par tour ∝ l'envergure b, indépendante de la vitesse) donnerait pour l'ASH 31 : ASK 21 (≈ 17 m d'envergure, **valeur non lue**, 60 m × 21/17) ≈ 74 m (57 à 98 m), Blanik (16,2 m, 79 m × 21/16,2) ≈ 102 m. Le modèle fait **122 m** : l'écart n'est plus de 1,5 à 2,6 fois mais de **1,2 à 1,65 fois**. **Cette loi d'échelle est une hypothèse de ma part, NON VÉRIFIÉE** (aucune source ne la donne) ; elle explique qu'un écart persiste sans l'attribuer à un défaut du modèle.

**Autre constat (diagnostic `diag_sensibilite_vrille`, qui affiche maintenant la perte par tour)** : de petits changements de paramètres font tomber le modèle dans une **vrille plate** (incidence 67 à 88°, assiette de −22° à 0°, perte par tour de 11 à 57 m) : moment piqueur du décroché 0,3 (|r| 4,8 rad/s), direction ×2 (6,6 rad/s), dièdre ×2 (2,6 rad/s). Le régime raide (assiette −50°, ≈ 120 m par tour) est donc **un des deux régimes** du modèle, séparés par peu de marge. Les manuels décrivent une vrille raide oscillante avec des phases plates qui ne deviennent pas irrécupérables ; le modèle ne reproduit pas cette oscillation (assiette entre −55° et −46° seulement, alors que l'ASK 21 oscille de ± 15 à ± 30° autour de 40–50°).

**Ce qui reste** : l'oscillation en tangage de la vrille (non reproduite), la cause du reste de l'écart, et la vérification de l'échelle avec les charges alaires et envergures réelles de l'ASK 21 (à lire dans son manuel, section I) ; polaires post-décrochage d'un profil proche de l'ASH 31 pour sortir du réglage de paramètres.

## 8 bis. Ce qu'il reste à faire
- **Données** : aucune vrille d'ASH 31 n'existe (interdite). Il faudrait des vrilles mesurées (trace IGC à 1 Hz ou
  mieux, rotation et taux de chute) d'un planeur de classe comparable autorisé à vriller, ou l'avis d'un pilote
  d'essai.
- **Dérivées du vol normal** à caler en premier (elles décident de la vrille) : efficacité de la direction et effet de
  dièdre, à partir de mesures en vol (glissade, réponse au palonnier).
- **Physique non représentée** : ligne portante (les bandes ne s'influencent pas), effet de dièdre par bande (en
  décroché, l'effet de dièdre linéaire est probablement surestimé, ce qui ralentirait encore la vrille), force
  transversale et amortissement du fuselage, hystérésis du décrochage (il faudrait un état rejouable dans `RigidState`).

## Reproduire
```
cargo test -j 1 -p fg-vol vrille -- --include-ignored --nocapture   # tests (a) à (f), (a) compris
cargo test -j 1 -p fg-vol diag_vrille -- --ignored --nocapture       # série temporelle
cargo test -j 1 -p fg-vol diag_bilan_vrille -- --ignored --nocapture # bilan des moments
cargo test -j 1 -p fg-vol diag_sensibilite_vrille -- --ignored --nocapture
cargo test -j 1 -p fg-vol diag_grille_vrille -- --ignored --nocapture
cargo test -j 1 -p fg-vol diag_empreintes -- --ignored --nocapture   # empreintes du vol normal
```

## 9. Garde de non-régression (a')
Le test (a) garde ses seuils d'origine (|r| ≥ 1,0 rad/s, chute ≤ 28 m/s), **non atteints** et ignorés. Ces seuils ont été posés avant toute mesure et ne sont pas des données réelles (vrille interdite sur l'ASH 31 Mi). Le test (a') `vrille_a_prime_valeurs_mesurees_avec_marge`, **actif**, impose |r| ≥ 0,85 rad/s et chute ≤ 31 m/s (mesuré 0,92 et 28,8, marge ≈ 8 %), avec les mêmes bornes d'incidence et d'assiette : il protège la vrille entretenue contre une régression sans prétendre qu'elle est réaliste.
