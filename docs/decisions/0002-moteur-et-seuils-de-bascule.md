# 0002 — moteur et seuils de bascule (21/11/2026)

Statut : **ACCEPTÉ le 21/11/2026** par délégation de Mathis (« c'est toi qui gères à 100 % le repo »). Ce qui reste explicitement ouvert est listé en fin de document ; Mathis peut rouvrir cette décision à tout moment.
Sources : `docs/recherche/08` §1, `09` §1, `10` §2, `BIBLE.md` §4. Les chiffres viennent de ces documents ; ceux qui sont des estimations le restent ici.

## 1. Contexte
Il faut un hôte d'affichage pour un simulateur de vol à voile sur grand terrain réel, développé par Mathis, 1–2 personnes et des agents IA, cible Windows, PC modestes compris. Le savoir-faire Rust/Bevy existe déjà (Veystralis). Aucun crate de terrain mûr pour Bevy ≥ 0.19 n'est connu de `08` ; `10` §4 signale `bevytiles`, vérifié existant mais non testé.

## 2. Options
Notes sur 100 de `08` §1.3 (estimations argumentées) :
| Option | Total | Remarque |
|---|:-:|---|
| A. Bevy `=0.20.1` épinglé + terrain maison | 78 | recommandée par `08`, `09`, `10` |
| B. Bevy de Veystralis tel quel | 74 | six crates gelées, patchs surtout pour intérieurs et vaisseaux |
| C. Moteur maison wgpu | 68 | trois à six mois de plus, aucun risque levé avant M3 (estimation `08`) |
| D. Godot 4 + cœur Rust | 60 | |
| E. Unreal 5 + cœur Rust | 64 | raccourci Cesium/Google fermé (conditions d'usage) |
| F. Unity 6 + cœur Rust | 56 | |

## 3. Décision proposée
1. **Voie A** : Bevy `=0.20.1`, `default-features = false`, **zéro crate recopiée au jour 1**.
2. **Bevy sert d'hôte** (fenêtre, ECS, PBR, interface, entrées). Terrain, ciel, nuages, origine flottante : **dans notre crate de rendu** (`fg-rendu`).
3. **Seul `fg-rendu` dépend de Bevy.** Le cœur parle au rendu par un instantané d'état versionné (ADR 0004) : changer de moteur ne touche ni physique, ni météo, ni données. C'est l'assurance contre les erreurs de ce choix.
4. **Règle de patch** : un patch du moteur = une mesure avant/après, 3 passages, **gain ≥ 10 %** pour être gardé, inscrit dans un registre des patchs. L'amont non modifié est le témoin.
5. **Veystralis** : on reprend d'abord la **méthode et l'outillage** (origine flottante en ~20 lignes, `perf.json` avec alerte de régression, visionneuse pilotée par agents, compilation rapide) ; au plus **2 crates recopiées avant M3**, chacune après mesure. Candidats probables (`08` §1.4) : cache de pipelines, échelle de rendu, cascades d'ombres en cache, froxels.
6. **Banc n°0** (tranche de `TODO.md` §1) tranche l'ouvert de `BIBLE.md` §4 : Bevy Veystralis contre Bevy amont sur le corridor Lyon–Pilat. Le meilleur gagne. Si Bevy Veystralis gagne de ≥ 10 % sur 3 passages, on le reprend crate par crate, pas en bloc.

## 4. Seuils de bascule vers un rendu maison (option C, cœur et format de zone conservés)
Après **deux semaines d'optimisation**, bascule si l'un des trois est vrai (`08` §1.4) :
- (a) p99 > 16,6 ms en 1440p **ou** VRAM > 5 Go sur la RTX 3080 Laptop, zone de Lyon (MNT 25 m + imagerie 2,5 m) ;
- (b) > 8 ms de CPU par image sur le portable minimal visé, scène vide ;
- (c) plus de 3 crates recopiées **ou** plus de 5 000 lignes d'écart avec l'amont.

Bascule vers Unreal (E) : seulement si l'objectif devient une vitrine visuelle portée par une équipe C++ humaine. Ce n'est pas le projet décrit.

## 5. Ce que le choix coûte
Gel de version (pas de nouveautés amont, VR comprise), recompilations longues si on touche `bevy_render` (6 min 30 pour `bevy_pbr` chez Veystralis, `08` §1.2), une branche « moteur » à propriétaire unique. DLSS seulement sur RTX sous Vulkan : la mise à l'échelle repose sur notre échelle de rendu et l'anticrénelage temporel.

## 6. Conditions juridiques
Les patchs viennent d'un dépôt privé d'AstroQuestStudio. Les réutiliser dans un dépôt d'IPSA Flight exige un **dépôt de patchs MIT/Apache-2.0 partagé** par les deux projets, pas une copie de dossier (`08` §1.4, BIBLE Q6, Q8).

## 7. Mesures à produire (dans le dépôt, tableau commité)
Banc n°0 : images/s, temps d'image au 99e centile, mémoire (RAM, VRAM), temps de démarrage à froid, sur RTX 3080 Laptop et sur machine modeste (Q2). Protocole froid/chaud, 3 passages, mêmes entrées.

## 8. Risques
- Aucun crate de terrain mûr : le terrain est notre plus gros chantier (banc n°1 `bevytiles` contre terrain maison).
- Mémoire épuisée chez Veystralis sur carte intégrée (5 fois sur 5, `08` §1.2) : le terrain ne reprend pas son code, il utilise une grille partagée + atlas de hauteurs (ADR 0003).
- Dépendre de crates tierces de rendu est le premier risque à éviter.

## 9. À décider par Mathis
1. Valider la voie A et la règle de patch à 10 %.
2. Q6 : accès au dépôt Veystralis pour le banc n°0 et liste des travaux moteur à reprendre.
3. Q2 : PC minimal visé (fixe le seuil (b)).
