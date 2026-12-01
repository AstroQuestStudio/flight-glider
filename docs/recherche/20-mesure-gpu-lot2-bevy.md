# 20. Où part le temps d'une image ? (30/11/2026, avant de toucher à Bevy)

**But** : décider si le lot 2 des PR Bevy (cache des groupes de liaison GPU, #26418 + #26095, coût **CPU** de rendu) vaut une recompilation d'une heure. Règle du dépôt : on ne porte une PR que si la mesure dit qu'elle aide.

**Conditions** : portable i7-1165G7 + Iris Xe, 720p, `fg-rendu --lyon --remorque --cap 0 --bench 25 --profil`, scène complète. **Horloge CPU relevée à 1201 MHz sur 2803 MHz** : la machine est bridée, tous les chiffres sont **relatifs** (voir `docs/recherche/` sur la dérive de la machine) ; les mesures propres sur machine reposée donnaient 211 i/s à 720p.

## Mesure 1 : répartition CPU / GPU (`--profil`)

| Poste | ms par image |
|---|---|
| image totale (142 i/s, p99 9,0 ms) | 7,05 |
| **encodage CPU de toutes les passes de rendu** (Bevy) | **≈ 0,25** (passe principale 0,142 ; SMAA 0,042 ; clustering 0,029) |
| tâches de fond du terrain (autres fils) | 8,8 (s'additionnent entre fils, hors chemin critique) |
| logique de jeu (nuages, bâtiments, simulation, HUD…) | ≈ 0,5 |
| **GPU : passe principale opaque** | **2,9** |
| GPU : SMAA | 0,57 |
| GPU : allocation d'uniformes / dépaquetage / clustering | 0,29 / 0,16 / 0,14 |

**Conclusion 1** : le CPU de rendu pèse 0,25 ms sur 7 ms. **Les PR de cache de groupes de liaison (lot 2) ne peuvent pas gagner plus de ~0,2 ms ici** : **non justifiées**, on ne les porte pas. L'image est limitée par le **GPU** (≈ 4,2 ms de passes) sur cette carte graphique intégrée.

## Mesure 2 : coût GPU par fonction (essais A/B, sans anticrénelage, 15 s chacun)

| Cas | i/s | GPU, passe principale (ms) | morceaux de terrain |
|---|---|---|---|
| base | 187 | 3,67 | 228 |
| sans bâtiments | 161 | 3,14 | 228 |
| sans arbres | 182 | 3,75 | 228 |
| sans détail fin (`--sans-micro`) | 189 | 2,35 | 171 |
| sans ombres cuites | 149 | 3,80 | 228 |

**Lecture prudente (bruit élevé, une seule série)** : les arbres et les ombres cuites ne coûtent rien de mesurable au GPU ; les bâtiments ≈ 0,5 ms ; le **détail fin du sol avec ses textures de 2048 px ≈ 1,3 ms** (le nombre de morceaux change aussi : 171 contre 228, la couche de photos à 0,5 m n'est pas chargée de la même façon). Les cases « i/s » ne suivent pas les ms de GPU parce que la machine bridée varie d'une série à l'autre.

**Trois mesures supplémentaires écartées** (`--sans-detail`, `--prepass`, base refaite) : elles sont tombées à **60 i/s pile**, signe d'un changement d'état de la machine ou de la synchronisation verticale en cours de série ; inutilisables, à refaire sur machine reposée.

## Décisions

1. **Lot 2 (CPU de rendu) : abandonné** pour la 0.20.1. À revoir si une machine à processeur faible devient la cible.
2. **L'image est limitée par le GPU** (passe principale ≈ 3 ms à 720p sur Iris Xe), mais **le détail fin du sol n'est pas le coupable** : voir la correction ci-dessous. Pistes encore ouvertes, à mesurer avant d'agir : bâtiments (≈ 0,5 ms), SMAA (0,57 ms), nombre de morceaux de terrain, rendu à résolution dynamique (#24280 + #25226, lot 5).
3. Refaire les séries A/B **sur machine reposée** (horloge CPU lue, aucun autre programme) avant de modifier quoi que ce soit.

## Correction du même jour : série alternée A/B/A/B (720p, 12 s par cas, sans AA)

| Cas | tour 0 (i/s) | tour 1 (i/s) |
|---|---|---|
| base | 178 | 195 |
| `--micro 0` (mêmes morceaux, détail fin coupé) | 198 | 193 |
| `--sans-detail` (sans photos à 0,5 m) | 151 | 150 |

**Lecture** : le bruit entre deux tours du même cas atteint ±10 %. Couper le détail fin ne change rien de mesurable (198/193 contre 178/195) : **l'estimation « ≈ 1,3 ms » de la première série était un artefact** (`--sans-micro` change aussi le nombre de morceaux chargés). Sans les photos à 0,5 m, c'est même **plus lent** (150 i/s), probablement parce que le chemin de repli recrée plus de morceaux. Aucune optimisation de la texture du sol n'est justifiée par ces mesures ; la cible reste à trouver, et le plancher visé (120 i/s à 720p) est tenu avec marge sur cette machine (≥ 178 i/s).

**Non vérifié** : le détail par fonction ci-dessus (une seule série bruitée) ; l'effet réel d'une texture de détail plus petite ; le comportement sur une carte dédiée.

## Annexe : test de fumée (30/11, main = PR #84)

20 modes lancés en capture 640×360 (`essai`, `--moto`, `--ancien`, remorquage, au sol, formation, remorqueur piloté, vues aile / loin / cockpit / fil / décor, AA TAA et MSAA, qualités léger et ultra, nuages volumétriques, ascendances, regard libre, journée excellente) : **20 sur 20 produisent une image, aucune panique**. Limite : on ne contrôle que l'absence de plantage et la production de l'image, pas son contenu.

## Annexe : piège multi-caméras (fusion des bords)

Une caméra 2D supplémentaire (MSAA par défaut) sur la même fenêtre que des caméras 3D à MSAA coupé **fausse le mélange** : les bandes de fusion sortaient presque noires quelle que soit l'opacité, puis, une fois le MSAA coupé sur cette caméra 2D, les vues voisines devenaient vides. Solution retenue : aucune caméra 2D de plus, l'interface de fusion cible la caméra 3D de chaque vue (`UiTargetCamera`).

## Annexe : coût des nuages volumétriques (`--nuages-vol`), 30/11 en fin de nuit

Série alternée de 3 tours, 720p, 12 s par cas, sans anticrénélage, `--agl 1500 --mois 7 --heure 14` (cumulus présents).

| Cas | tour 1 | tour 2 | tour 3 | moyenne |
|---|---|---|---|---|
| sans nuages volumétriques | 223 | 158 | 175 | 185 i/s |
| avec nuages volumétriques | 160 | 169 | 170 | 166 i/s |

**Lecture** : coût moyen ≈ **−10 %** (le bruit entre tours atteint ±15 % ; le tour 1 « sans » est une valeur haute isolée). Cela recoupe le « +11 % » mesuré plus tôt et **contredit le « +40 % »** de la liste de chantiers, qui date d'une version antérieure. Plancher de 120 i/s tenu dans les deux cas. Ce qui reste du chantier 6 : affiner la définition des nuages et juger à l'œil les artefacts de régénération en vol (fondu et hystérésis déjà fusionnés) : **non jugé ici**, aucune image fixe ne le montre.

## Annexe : borne haute du gain d'un LOD des bâtiments (30/11, fin de nuit)

Série alternée de 3 tours, 720p, 12 s par cas, sans anticrénélage, `--agl 700`.

| Cas | tour 1 | tour 2 | tour 3 | moyenne |
|---|---|---|---|---|
| bâtiments à 4,5 km (défaut) | 174 | 153 | 173 | 167 i/s |
| bâtiments à 1,5 km (`--rayon-bati 1500`) | 176 | 174 | 176 | 175 i/s |
| sans bâtiments (`--sans-bati`) | 175 | 170 | 171 | 172 i/s |

**Lecture** : même en **supprimant tous les bâtiments**, on ne gagne que ≈ 3 % (172 contre 167 i/s), dans le bruit de la machine (±10 %). Un LOD des bâtiments (formes simplifiées au loin, fondu) ne peut donc pas apporter plus que cela : **non justifié par la mesure, non construit**. À revoir si le nombre de bâtiments augmente fortement (autre agglomération, rayon > 6 km) ou sur un GPU plus faible. Le fondu visuel du bord (apparition des cellules à 4,5 km) reste un sujet esthétique, indépendant du coût ; il est caché par la brume à cette distance.

## Annexe : où va le temps de la passe opaque ? (01/12, `--profil`, 720p, `--agl 300`, sans anticrénélage)

**Machine bridée** : secteur, mode « performances maximales », mais l'horloge du processeur reste à **1 201 MHz sur 2 803** (bridage thermique ou constructeur, hors de contrôle). Les images par seconde varient de ±40 % d'une série à l'autre (77 à 134 i/s pour le même cas) ; elles ne permettent aucune conclusion. On compare donc le **temps GPU de la passe opaque**, mesuré par passe (`render/main_opaque_pass_3d/elapsed_gpu`), moyenne de 3 à 4 séries alternées de 8 s.

**1. Le CPU de rendu n'est pas le problème.** Encodage de la passe opaque : **0,16 ms par image** pour les 228 morceaux de terrain et tout le reste (total CPU du rendu < 0,3 ms). Réduire le nombre d'appels de dessin (instancing, clipmaps) ne peut gagner **qu'une fraction de ces 0,16 ms** : **non justifié**, et non fait. Le seul poste CPU notable est la fabrication des morceaux de terrain en tâche de fond (10,6 ms par image **cumulés sur les fils d'arrière-plan**, hors fil de rendu).

**2. Le GPU : les bâtiments pèsent ≈ 1,3 ms.**

| Cas | passe opaque GPU (moyenne) | écart au cas complet |
|---|---|---|
| tout | 4,90 ms | — |
| sans bâtiments | 3,62 ms | **−1,28 ms** |
| sans façades | 4,54 ms | −0,36 ms |
| toits plats | 4,50 ms | −0,40 ms |
| palier de détail des maisons coupé | 5,00 ms | 0 (bruit) |
| sans arbres, sans eau, sans ombres, sans micro-détail | 4,6 à 5,0 ms | ≤ 0,3 ms, dans le bruit |

Selon le rayon d'affichage des bâtiments : 4 500 m **4,49 ms**, 3 000 m 4,25, 1 500 m 4,04, 600 m 3,74, aucun 3,40. Le coût croît régulièrement avec le rayon (≈ 0,3 ms par palier) et il reste ≈ 0,3 ms même à 600 m.

**Lecture honnête.** Le « ≈ 3 % » de l'annexe précédente (en i/s, à 700 m) et le « ≈ 20 % de la passe opaque » d'ici (en ms GPU, à 300 m) ne se contredisent pas : à 170 i/s la limite n'est pas toujours la passe opaque. Ramener le rayon des bâtiments de 4 500 à 1 500 m économise ≈ 0,45 ms GPU (≈ 7 % d'une image de 7 ms) : c'est un **réglage de palier de qualité** (ADR 0007), pas une optimisation sans perte. Le reste de la passe (≈ 3,4 ms : terrain, ciel) n'a pas été décomposé.

**Pas fait, à ne pas présenter comme fait** : instancing, clipmaps, textures virtuelles, fondu entre paliers de bâtiments. Aucune ne s'appuie sur un écart mesuré à combler ; la première priorité de mesure reste une machine non bridée.

## Annexe : nuages volumétriques, 01/12 (coût et artefacts)

**Coût** (720p, `--agl 1500 --mois 7 --heure 14`, sans anticrénélage, 5 tours alternés de 8 s) : **142 i/s sans** contre **122 i/s avec** `--nuages-vol` (médianes ; valeurs avec : 123, 122, 78, 142, 121), soit **≈ −14 %**, cohérent avec les −10 % de l'annexe précédente et **toujours loin du « +40 % »** d'une ancienne liste. Le temps GPU par passe n'a pas pu être isolé : la machine est bridée (voir l'annexe précédente) et la lecture de la minuterie GPU renvoie parfois ≈ 0,002 ms (mesure ratée), donc **seuls les i/s médians sont retenus**.

**Artefacts de régénération en vol : non jugés visuellement.** Revue du code (`sky.rs`, parc de nuages) : un nuage n'apparaît et ne disparaît que par un fondu d'échelle lissé (`FADE_S` = 2,5 s, smoothstep), `dt` est borné à 0,1 s (un à-coup d'image ne fait pas sauter l'échelle de plus de ≈ 6 %), les nuages sortants deviennent des **fantômes** qui s'effacent sur place, l'hystérésis (entrée sous `CLOUD_RANGE`, sortie au-delà de `CLOUD_KEEP` fois ce rayon) évite les va-et-vient, et l'orientation de chaque nuage est tirée de son identifiant, donc stable. **Rien dans ce mécanisme ne produit de saut par construction.** Mais six captures espacées de 1 s sous le ciel de juillet à 14 h **ne contenaient aucun nuage** (l'air ne forme pas de cumulus à ce moment, déjà constaté), donc **rien n'a été observé** : l'absence d'artefact n'est pas démontrée. Il faudrait un scénario où des cumulus se forment (autre date ou heure) et un œil humain sur une séquence.
