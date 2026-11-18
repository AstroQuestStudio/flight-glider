# 10 — Confrontation des réponses ChatGPT (A, C) avec les analyses 08 et 09

*18/11/2026. Sources lues en entier : `_agents/analyse-ultime/reponse-A.md`, `reponse-A2.md` (ChatGPT, architecte moteur), `reponse-C.md`, `reponse-C2.md` (ChatGPT, avocat du diable), puis `08-analyse-ultime-fable.md` et `09-analyse-ultime-astra.md`. Les messages A et C sont des amorces ; le fond est dans A2 et C2. Balises reprises des sources : **[Fait]** lu dans une source ; **[Estimation]** calcul ou jugement ; **[Hypothèse]** choix proposé. Marque **[Vérifié ici]** = contrôlé par l'auteur de cette note (précisé à chaque fois) ; sans cette marque, une affirmation de ChatGPT reste **non vérifiée** : ses [Fait] ne citent que des noms de sites, jamais d'URL, donc aucun n'est traçable tel quel.*

## 1. Convergences solides (les quatre analyses)

- **Moteur** : Bevy 0.20.1 épinglé, cœur de simulation Rust hors moteur, sans fenêtre ; Unreal, Godot, Unity et wgpu maison écartés (08 §1.4, 09 §1, A2 §1, C2 §3). Réserve : C2 garde Unreal comme « repli stratégique », 09 le classe deuxième (70/100).
- **Architecture** : deux mondes (vérité / présentation) ; pas fixe, rendu interpolé entre deux états ; positions en `f64`, rendu en `f32` relatif à une origine recentrée ; formats versionnés (planeur, zone, trace) ; le rendu ne doit jamais changer la physique (A2 §4.3 : « la qualité graphique ne doit jamais modifier les performances du planeur » ; C2 §7 idem).
- **Données** : IGN en Licence Ouverte 2.0, WorldCover CC BY 4.0, ERA5 ; BD TOPO préférée à OSM (08 §3.4, A2 §6.4) ; manifeste de provenance par couche ; aucune orthophoto 20 cm partout. **[Vérifié ici]** les volumes de 08 §3.1, 09 §4 et A2/C2 §6 concordent : BC1 à 2 m sur 275 000 km² = 34,4 Go (45,8 Go avec pyramide) ; 20 cm = 3,44 To ; MNT 5 m `u16` = 22 Go (recalcul simple, surface × octets ÷ pas²).
- **Terrain** : quadtree à niveaux de détail, pyramide de tuiles, préchargement le long de la vitesse, repli sur la tuile parente, jamais de blocage du fil de rendu ; tout local (hors ligne).
- **Météo** : ERA5 ne donne pas les thermiques individuels, seulement le cadre statistique ; w* de Deardorff = échelle, pas la vitesse au centre ; thermiques à cycle de vie (Allen) sans grille 3D géante ; corrélations préservées (journées analogues, 09 §5.3 ; C2 §5) ; nuages issus du même état que la physique (A2 §8.5, C2 §5) ; onde = chantier à part.
- **Condor 3 est solide** : 6 degrés de liberté, thermiques à cycle de vie, soleil et occupation du sol, ondes. Aucune analyse ne promet de le battre en une semaine ; « 50 fois mieux » reste interne (C).
- **Plan** : une semaine = tranche verticale à Lyon (pas de VR, multijoueur, cockpit matériel, nuages volumétriques) ; 3 mois = alpha ; 1 an = bêta étendue, « conditionnelle » pour A2/C2. Un seul responsable d'intégration ; tâches d'agents bornées avec tests et preuves.
- **Fidélité** : polaire à 3–5 % comme première cible ; une trace IGC seule ne valide pas un modèle de vol ; chaque paramètre porte source et incertitude ; ASH 31 Mi = performances sûres, qualités de vol approchées ; Goat 4 = test de la chaîne « plans → modèle ».
- **Droit** : convention IPSA Flight / AstroQuestStudio avant tout code commun ; statut de licence de SoaringEVO à clarifier ; traces IGC seulement avec consentement ; nom à vérifier ; assets Fab : pas de redistribution autonome.

## 2. Divergences : qui dit quoi, et le mieux argumenté

| Sujet | Positions | Le mieux argumenté |
| :-- | :-- | :-- |
| **Bevy modifié** | 08 : non modifié au départ, ≤ 2 crates recopiées avant M3. 09 : « sélection de correctifs » notée 86 contre 79 pour l'amont. A2 : version figée + registre de modifications. C2 : fork « intégré sélectivement » | **08** : écart mesuré (≈ +2 700 / −240 lignes sur 150 000, majorité des patchs pour intérieurs et vaisseaux, 6 min 30 de recompilation). Reprendre la règle de **09** : amont = témoin, un patch reste si ≥ 10 % de gain sur 3 passages |
| **Fréquence du pas** | 08 : 240 Hz (< 0,2 ms/pas, [Estimation]). 09 : 120 Hz, essai à 240. A2 : cible 240 « pas une preuve », comparer 120/240/480. C2 : 120 Hz, comparer 60/120/240/400 | **A2/C2** : on choisit la fréquence la plus basse qui converge. 08 ne l'a pas mesurée. À trancher par un test à J3 |
| **Modèle de vol, semaine 1** | 08 : corps rigide 6 ddl ancré polaire (M0). 09 : point-masse énergétique, 6 ddl à 3 mois. A2 : 6 ddl simplifié. C2 : 6 ddl rigide dès J2 | **08** (tests chiffrés qui bloquent la marche suivante). **09** apporte le repli : point-masse si le 6 ddl dérape à J3 |
| **Déterminisme** | 08 : « bit à bit » sur une même version (`libm`). 09 : même binaire, même architecture. A2 : strict sur configuration contrôlée, tolérances entre machines, et réfute la re-simulation indéfinie côté clients | **A2** : 08 §2.3–2.4 fonde l'anti-triche sur la re-simulation ; A2 : « le serveur fera autorité sur les états de vol » |
| **Période climat** | 08 : 1995–2025 (héritée de `06`, 31 ans). 09 : 1991–2020 + 2021–2025 hors échantillon. A2 et C2 : 1996–2025 (30 ans exacts) | **09** pour le jeu d'épreuve hors échantillon ; A2/C2 pour relever que 1995–2025 compte 31 ans |
| **Terrain** | 08 : CDLOD, grille partagée, atlas de hauteurs, écrit par nous ; « aucun crate de terrain mûr pour Bevy ≥ 0.19 ». 09 : tuiles 257², archives indexées. A2 : tester `bevytiles` dès J1 | **08** pour le coût mémoire mesuré chez Veystralis. Mais son affirmation « aucun crate mûr » est contredite par A2 : voir §4 (`bevytiles`) |
| **Zone de la semaine** | 08 : Lyon entière, 200 × 218 km (25 m + 5 m/px). 09 : corridor Lyon–Pilat ≈ 60 × 30 km, puis 100 × 100. C2 : 50 × 50 à 80 × 80 km. A2 : emprise réduite | **09/C2** pour la faisabilité ; 08 pour le banc n° 1 chiffré (p99 ≤ 16,6 ms, VRAM ≤ 4 Go). Compromis : corridor d'abord, 100 × 100 en banc |
| **Repère** | 08 : Lambert-93 plan, courbure à l'affichage. 09, A2, C2 : ECEF `f64` + ENU local | **08** pour la v1 (natif IGN, 196 m d'abaissement à 50 km). **09/A2** apportent la distinction altitude ellipsoïdale / IGN69, absente de 08 |
| **Imagerie semaine 1** | 08 : WMTS IGN 5 m à débit poli après un mot à l'IGN. 09 : carré de contrôle RGE ALTI. A2/C2 : MNT d'abord | **08** (volume et conditions chiffrés), sous réserve de l'accord IGN |
| **Mise à l'échelle** | 08 : échelle de rendu maison + TAA, DLSS seulement RTX/Vulkan. A2 : TAA + upscaling générique, DLSS en option | Équivalents ; A2 ajoute « pas de génération d'images pour masquer le streaming » |
| **Publication** | A2 : code privé, outils et formats ouverts plus tard. 08 : dépôt de patchs permissif partagé avec l'association | Non comparable : voir §6 |

## 3. Apports propres à ChatGPT, absents de 08/09 (à garder)

- **Rendu multi-qualité** (A2 §8, C2 §7) : quatre profils (bas GTX 1650, moyen 1660/2060, élevé 3080 Laptop, ultra 4070 Ti+) ; liste fixe de ce qui varie (ombres, nuages, végétation, LOD) et de ce qui **ne varie jamais** (polaire, thermiques d'une compétition, commandes) ; budget VRAM par poste (A2 : terrain 1,5–2 Go, nuages 0,5–0,8, tampons 1–1,5, réserve 1–1,5 ; ≈ 6,5 Go suivis) ; pas de path tracing comme mode principal ; indicateurs de streaming (évictions, écart LOD demandé/disponible) au même rang que les FPS.
- **Dimensionnement** (A2 §6) : demi-France ≈ 6,3 × la zone de Lyon ; trois niveaux de terrain (paysage lointain / terrain de vol / approche, le niveau C seulement aux aérodromes et corridors) ; trois paliers à un an : zone navigable de base « plausible », régions détaillées « plausible avec forte automatisation », tout photoréaliste validé « peu réaliste » ; « une grande continuité plutôt qu'une petite carte magnifique ».
- **Concurrents** : taxonomie DCS SFM/AFM/PFM/EFM (calibrer chaque planeur, C2 §2) ; Silent Wings utilisé en simulation logicielle avec ArduPilot (valeur de l'interface vers des outils de recherche) ; Condor vend un pack XC avec instruments en plus : ne pas faire du retrait d'instruments un levier (A2 §3.1, C2 §13).
- **Atmosphère** : trois modes (climatologie, date historique, scénario figé de compétition, ordre de priorité C > A > B chez A2) ; « laboratoire d'aérologie » (visualiser pourquoi le planeur monte) ; **proposition de valeur = explicabilité** (C2 §19).
- **Propriété intellectuelle** : liste de 10 points à régler (A2 §12.1) ; les bénévoles ne cèdent pas leurs droits par simple participation (L113-9 limité aux salariés, L131-3 exige des droits cédés délimités, C2 §12) ; trois phases pour l'association (recherche, précommercialisation, exploitation) ; JSBSim LGPL-2.1 : référence de validation seulement ; export IGC simulé jamais présenté comme homologué FAI ; règles OGN (24 h, préférences DDB) ; RGPD : une trajectoire reste identifiante même pseudonymisée (CNIL).
- **Modèle économique** (A2 §13, C2 §13) : achat unique hors ligne, pas d'abonnement obligatoire, version démo gratuite, clubs sur devis, services de compétition plus tard, ni boutique ni mods payants au départ ; ne pas présenter le simulateur comme moyen de formation certifié.
- **Risques et pilotage** : seuils go/no-go J7 / J30 / J45 / J90 (C2 §11) ; 20 choix explicitement déconseillés (C2 §17) ; tableau de métriques avec « pas de moyenne qui masque une défaillance » (C2 §16) ; mesurer les agents au taux de tâches intégrées, pas aux lignes (A2 §14).
- **Outils** : COG/GeoTIFF/GeoPackage pour les sources, KTX2/Basis Universal pour les textures, DuckDB/Parquet pour les tableaux (A2 §9).

## 4. Affirmations de ChatGPT douteuses ou invérifiables

| Affirmation | Statut |
| :-- | :-- |
| `ziv/bevytiles` v0.2 compatible Bevy 0.20, MIT/Apache-2.0, issu d'un simulateur de vol, démo Esri + Mapzen/AWS (A2 §6.7) | **[Vérifié ici]** page GitHub lue : le dépôt existe et ces points y figurent. Non vérifié : qualité, performances, chargement de données IGN locales (les trois tests de A2 restent à faire). À noter : contredit la phrase de 08 §1.3 « aucun crate de terrain mûr pour Bevy ≥ 0.19 » |
| ERA5 `sshf` positif vers le bas ; le filtre `sshf > 0` est faux (A, A2) | **[Vérifié ici]** par recherche web : la définition ECMWF du paramètre 146 indique « positive downwards » (page `param-db` illisible, confirmation par la définition GRIB ECMWF et un article de 2026). Conséquence : `06` (ligne 55, `sshf > 0`) et donc 08 sont à corriger ; 09 l'a déjà (§5.2) |
| Condor 3 : moteur à « 500 fois la fréquence d'affichage » (C, C2), « huit zones météo » (A2) | À contrôler. 08 dit « fréquence non publiée » et « 5 zones météo ». Lire manuel et page éditeur ; 500 × l'affichage n'est de toute façon pas une fréquence absolue |
| Condor : 64 pilotes, vol inversé et voltige, flexion visuelle, mode instructeur (C2, A2) | Non vérifié |
| MSFS 2024 : CFD optionnelle, grille 20 × 20 × 20 à 100 Hz (C2 §2) | Non vérifié ; ne pèse pas sur les décisions |
| Copernicus DEM GLO-30 : restrictions d'accès en 2026 (C2 §6.4) | Non vérifié, contredit `06`/`02` (« ouvert »). À lire sur le site Copernicus avant tout usage hors France (Jura suisse) |
| L113-9 (salariés) et « personnes accueillies en structure de recherche », L131-3 (C2 §12) | Plausible, non relu sur Légifrance ; à faire valider par un juriste |
| Classes de Nice 9, 41, 42 pour la marque (C2 §12) | Plausible, à confirmer avec l'INPI |
| Règles OGN, CNIL, `big_space` « peut servir » (A2 §6.8) | Non vérifiés ; 08 dit que `big_space` n'a qu'une préversion pour la 0.20 |
| Prix : 59 € (A2), 35–55 € (C2) | Aucune source, aucune étude ; **ne rien en tirer** (les deux le disent) |
| Superficie 550 000 km², ratio 6,3 | Superficie : non sourcée ici (ordre de grandeur connu) ; 275 000 / 43 600 = 6,3 **[Vérifié ici]** |
| DCS : compression 25–30 % (A2) | Non vérifié ; sans effet sur le plan |

## 5. Les 20 premières actions comparées, et la liste fusionnée (25 actions)

Comparaison : **08** commence par les trois décisions écrites, puis la convention, puis les données ; **A** commence par la convention, puis le workspace, puis le terrain (`bevytiles`), le vol 6 ddl et le build ; **C** commence par l'entité propriétaire, l'audit SoaringEVO, l'antériorité du nom, puis CI et interfaces, et finit sur l'essai pilote ; **09** met le banc et le dossier de polaire en premier. Manquaient à 08 : l'antériorité du nom *avec recherche élargie*, la CI, le test d'un crate de terrain existant, le scénario de démo écrit, la réservation des machines de test, le signe de `sshf`, l'altitude IGN69, le test de convergence, les profils bas/moyen/élevé, le go/no-go. Manquaient à A et C : l'ADR écrit, Veystralis, Cortex, le registre de licences, NMEA/XCSoar.

| N° | Action | Responsable | Vient de |
| :-: | :-- | :-- | :-- |
| 1 | Convention IPSA Flight / AstroQuestStudio : propriété, apports préexistants, contributions bénévoles, vente ; avis d'un juriste | porteur + association | 08 A C 09 |
| 2 | Rédiger les ADR 0002 (moteur, seuils de bascule), 0003 (zone, Lambert-93, altitudes), 0004 (cœur, pas, déterminisme) | agents, validation porteur | 08 |
| 3 | Audit des auteurs et licences de SoaringEVO ; licence de `soaring-core` | porteur + agents | 08 C |
| 4 | Recherche d'antériorité du nom (France, UE) ; nom de code neutre en attendant | porteur | 08 A C |
| 5 | Fixer le scénario de démo écrit : corridor, départ en altitude, parcours témoin, critères de réussite | porteur + pilote d'essai | 09 C |
| 6 | Réserver machines de test (3080 Laptop, PC de club ou iGPU), protocole froid/chaud, 150 Go de disque | dév | 09 08 |
| 7 | Workspace Rust, Bevy `=0.20.1`, CI, index Cortex, gabarit de tâche d'agent (fichiers permis, tests, preuves) | agents + dév | 08 C A |
| 8 | Interfaces signées : `air(p,t)`, `planeur.toml`, instantané, schéma de zone ; unités, repères, altitude IGN69 vs ellipsoïdale | dév noyau | C 09 08 |
| 9 | Dossier constructeur ASH 31 Mi 21 m : polaire relevée par deux lecteurs, charges, incertitudes | équipe physique | 09 C |
| 10 | Essai de `bevytiles` (3 tests de A2) contre le terrain maison de 08, sur le corridor puis 100 × 100 : banc n° 1 | agents + dév rendu | A 08 |
| 11 | Télécharger MNT 25 m et 5 m, occupation du sol, imagerie (WMTS poli après un mot à l'IGN) ; manifeste de licences | agents | 08 09 |
| 12 | `zonegen` v0 + carré de contrôle ; métrologie (raccords, trous, datum, hauteur GPS) | agents + équipe physique | 08 09 |
| 13 | Visionneuse : origine flottante, chargement asynchrone, repli sur le parent | dév rendu | 08 09 |
| 14 | `fg-vol` M0 : tests de polaire, phugoïde, roulis ; test de convergence 120/240/480 Hz | dév noyau, revue équipe physique | 08 A C |
| 15 | Corriger `06` (signe de `sshf`) ; table `climat` v0 mois × heure × régime sur un extrait ERA5 | équipe météo + agents | A 09 |
| 16 | Lots ERA5 complets en tâche de fond ; 2021–2025 réservés à l'épreuve | agents (file lourde) | 09 |
| 17 | `fg-atmo` v0 : thermiques sans état, pente simple, marqueurs de cumulus, tests statistiques | agents + équipe météo | 08 C |
| 18 | Commandes, HUD, vario, sons | dév / intégrateur | C A |
| 19 | Export IGC, rejeu, NMEA vers XCSoar ; vérification dans SeeYou et XCSoar | agents | 08 09 |
| 20 | Accord écrit puis reprise de l'outillage Veystralis (compilation rapide, `perf.json`) | porteur (accord) + dév | 08 |
| 21 | Cinq traces IGC consenties (cadre RGPD écrit) et trois pilotes d'essai | équipe physique + club | 08 A C |
| 22 | Bancs par profil bas/moyen/élevé : p50/p95/p99, VRAM, évictions ; amont contre correctifs | agents + dév | 09 A C |
| 23 | Séance J6 avec pilotes et essai à l'aveugle ; notes consignées | équipe physique + pilotes | 08 09 |
| 24 | Registre d'assets et de licences (Fab, ODbL exclu, `zonegen` refuse l'inconnu) | agents ; revue porteur | 08 A C |
| 25 | Build J7, vidéo, rapport de mesures et de limites ; décision go/no-go sur seuils écrits (J7, J30, J45, J90) | dév + porteur | C A 09 |

## 6. Points que le porteur doit trancher (hors liste déjà posée)

1. **Entité d'exploitation** : l'association seule, ou une société partenaire à terme ; mandat écrit du bureau (C2 §12–13).
2. **Politique de publication** : code privé et ouverture sélective (outils, formats, protocoles), ou dépôt permissif dès le départ ; règle pour les dépendances GPL/LGPL (autorisées hors exécutable, pour la préparation des données et la validation ?).
3. **Cible prioritaire du produit** : pilote de compétition virtuelle (circuits, équité météo, réseau tôt) ou expérience de vol et cockpits de club (C2 §18-E, A2 §16-E, 08 §7.1) ; elle ordonne les jalons de l'année.
4. **Période climatologique** : 1991–2020, 1996–2025 ou 1995–2025 (A2/C2/09/08), avec ou sans années réservées à l'épreuve.
5. **Responsable unique d'intégration** nommé (cité par A2, C2 et 09), avec droit de refuser une fusion.
6. **Règle de communication** : aucune promesse non démontrée (« mieux que Condor »), l'ASH annoncé « approché » tant qu'aucun pilote d'ASH 31 n'a jugé ; traces IGC sous cadre RGPD et responsable de traitement désigné.
7. **Budget réel sur douze mois** : temps bénévole hors examens, GPU de test, stockage, hébergement (C2 §18-D).
8. **Seuils go/no-go** de C2 (J7, J30, J45, J90) adoptés ou non comme règle de gouvernance.
