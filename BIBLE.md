# BIBLE — flight-glider (nom provisoire : « Gliderium », marque non vérifiée)

> **Mise à jour gouvernance (07/12/2026, NG-01) :** Par décision actée dans [`docs/NEXT-GENERATION.md`](docs/NEXT-GENERATION.md) et vérifiée dans [`docs/AUDIT-PUBLICATION.md`](docs/AUDIT-PUBLICATION.md), **AstroQuestStudio** pilote Flight Glider indépendamment pour une distribution open source (`GPL-3.0-or-later` visée) ; IPSA Flight est un utilisateur associatif potentiel sans exclusivité. Les mentions historiques d'IPSA Flight ci-dessous sont conservées comme archive de novembre 2026.

Document de référence unique. Il dit **ce qui est décidé**, par qui, quand, et ce qui reste ouvert.
Règle : une décision change ici d'abord, puis dans le code. Si un autre document le contredit, la BIBLE gagne, sauf mention contraire.
Dépôt **privé**, réservé aux membres actifs d'IPSA Flight. Dernière mise à jour : 18/11/2026.

Statuts : **DÉCIDÉ** (porteur) · **PROPOSÉ** (écrit, à valider) · **OUVERT** (question) · **VÉRIFIÉ** / **NON VÉRIFIÉ** (pour toute affirmation chiffrée).

## 1. Qui et pourquoi
- Le projet **appartient à l'association IPSA Flight (Lyon)**. Chef de projet : **Mathis**, qui fusionne (merge) toutes les demandes de fusion. DÉCIDÉ.
- Dépôt privé : https://github.com/AstroQuestStudio/flight-glider (compte de Mathis, plus simple) ; la propriété reste à l'association. À transférer à une organisation de l'association plus tard. DÉCIDÉ. Créé et poussé le 21/11/2026.
- **Le logiciel du simulateur (code) est développé par Mathis sur un autre PC** ; ce PC-ci sert à la recherche, aux décisions et aux documents. On synchronise par le dépôt (branches + PR). DÉCIDÉ.
- Ambition interne : un simulateur de vol à voile meilleur que Condor 3 (« 50× mieux » reste une ambition interne, jamais une promesse commerciale). DÉCIDÉ.
- Usage : d'abord l'association, puis les meetings, puis possiblement le grand public (produit vendable un jour). DÉCIDÉ.
- Cible : **Windows uniquement**. VR non prioritaire. DÉCIDÉ.
- Équipe prévue : Mathis + 1–2 personnes avec des agents IA pour le logiciel + une dizaine de personnes pour la physique. DÉCIDÉ.

## 2. Deux chantiers parallèles
- **A. Planeurs et cockpit** conçus d'après la réalité et des images de référence (jamais inventés).
- **B. Logiciel de simulation** nettement supérieur à Condor 3.

## 3. Planeurs (ordre)
1. **ASH 31 Mi** (configs 18/21 m, moteur) : premier planeur. Nom générique en interne (marque à Schleicher). DÉCIDÉ.
2. **Goat 4** : plans en domaine public (dessins DXF de M. Sandlin), sert de test du pipeline de création. DÉCIDÉ.
3. **Fauconnet (Avialsa A60)** : seulement **après** obtention de sa fiche de vol **et** accord de l'association (la cellule lui appartient). Aucune découpe ni modification avant relevés et accord ; berceau sous le patin avant tout. DÉCIDÉ.

## 4. Technologie (état du plan ultime, `docs/PLAN-ULTIME.md`)
| Sujet | Position | Statut |
|---|---|---|
| Moteur | Rust + **Bevy 0.20.1 épinglé** comme hôte d'affichage ; terrain, streaming, atmosphère écrits par nous | PROPOSÉ |
| **Bevy modifié de Veystralis** | Le porteur insiste : **énormément de travail de moteur et d'optimisation de qualité** y a été fait, ne pas le sous-estimer. Le plan disait « non modifié au départ » : **à arbitrer par une mesure** (banc n°0 : Bevy Veystralis vs amont sur le corridor Lyon–Pilat) ; le meilleur gagne. Accès au dépôt Veystralis requis (licence à clarifier) | **OUVERT** |
| Cœur de simulation | Rust `f64`, hors moteur, sans fenêtre, déterministe sur un même binaire ; multi-corps et liaisons dès M0 (remorquage) | PROPOSÉ |
| Rendu | `f32` relatif à une origine recentrée (~8 km), méthode Veystralis | PROPOSÉ |
| Repère | Lambert-93, courbure à l'affichage ; altitudes ellipsoïdale / IGN69 / pression / sol distinguées | PROPOSÉ |
| Terrain | Quadtree CDLOD, atlas de hauteurs, tuiles, repli sur la tuile parente ; banc n°1 : `bevytiles` contre notre terrain | PROPOSÉ |
| **Codec de terrain maison** | Oui (porteur 18/11). 3 classes (physique à erreur bornée / visuel de loin / détail synthétisé). Adopté si ≥ 10× plus petit à qualité perceptuelle égale (banc n°2). Format versionné, remplaçable. Voir `docs/decisions/0005` | DÉCIDÉ (principe) |
| Remorquage | Priorité haute : câble élastique, remorqueur à IA, rupture, largage ; treuil plus tard | DÉCIDÉ (principe) |
| Niveaux de difficulté | Par axes ; aides hors du cœur ; profils Découverte, Pilote, Compétition, Instructeur | DÉCIDÉ (principe) |
| Données | IGN (Licence Ouverte 2.0 : RGE ALTI, BD ORTHO, BD TOPO), Copernicus, ERA5 (CC-BY), ESA WorldCover ; **interdits** : thermal.kk7.ch, Bing/Google, aspiration de WeGlide | VÉRIFIÉ en partie |
| Climat | 1991–2020 pour le climat, 2021–2025 réservées à l'épreuve ; `sshf < 0` = chauffage (convention ECMWF) | PROPOSÉ |
| Thermiques | Modèle d'Allen (2006) sans état (graine, cellule, créneau) + cycle de vie | PROPOSÉ |
| Modèle de vol | Marches M0→M3 ; tests bloquants ASH 31 Mi 21 m à 540 kg : finesse 56 ± 1,5, chute mini 0,47 ± 0,03 m/s | PROPOSÉ |
| Premier jalon | « Lyon vole » : corridor Lyon–Pilat (~60×30 km), ASH 21 m, thermiques de la table climat, instruments, export IGC. ~65 % de chances en 7 jours ; ne prouve pas la supériorité sur Condor | PROPOSÉ |
| Portée géographique | Cible : la moitié de la France, par étapes | DÉCIDÉ (cible) |
| Réseau | Serveur autoritaire ; pas de re-simulation comme anti-triche | PROPOSÉ |

## 5. Ressenti (« meilleur que Condor 3 »)
Mesuré à l'aveugle par des pilotes de planeur (club de Corbas, si accord) : 5 critères, meilleur sur au moins 4. Leviers : latence < 20 ms, régularité d'image, bruit d'air, turbulence réaliste, flexion des ailes, câble. NON VÉRIFIÉ tant qu'aucun test n'a eu lieu.

## 6. Actifs, images, licences
- **Fab** : compte **personnel de Mathis**. Règle de travail DÉCIDÉE : **on ne prend que ce qui sert, on optimise (taille, format), puis on intègre**. Les fichiers bruts téléchargés restent hors du dépôt ; seuls les dérivés optimisés y entrent, avec une ligne dans `assets/REGISTRE.md` (source, licence, acheteur, empreinte, modifications). Un dépôt privé partagé avec des bénévoles est une zone grise pour une licence individuelle : **NON VÉRIFIÉ, à contrôler asset par asset** (mention « UE-Only » ou équivalent) avant l'ajout, puis à clarifier avec l'association si le compte doit changer de titulaire.
- Images générées par IA : seulement textures, identité visuelle, interface, ambiances. **Jamais** pour les cockpits ni les planeurs (réalité et photos de référence).
- Marque « ASH 31 Mi » à Schleicher : nom générique en interne. Nom du produit : vérification de marque à faire.
- Pas d'identifiant, de jeton ni de donnée personnelle dans le dépôt.

## 7. Méthode de travail
- Branches + demande de fusion (PR) ; **Mathis fusionne**. Personne ne pousse sur `main`. DÉCIDÉ. Détails : `CONTRIBUTING.md`.
- Toute affirmation physique ou aérodynamique chiffrée cite sa source ou sa mesure ; on valide contre des vols réels (traces IGC).
- Les agents IA travaillent sur leur propre branche ; leur sortie est relue ; `_agents/` n'est jamais commité.
- Pas de code avant que l'ADR concerné soit écrit et validé (`docs/decisions/`). Les ADR 0002–0004 sont à écrire.

## 8. Questions ouvertes (à poser et noter ici)
| # | Question | Réponse | Date |
|---|---|---|---|
| Q1 | Public de la première démo (bureau, pilotes, public) ? | — | |
| Q2 | PC minimal visé (iGPU récent, GTX 1650, autre) ? | — | |
| Q3 | Quelle moitié de la France ? | — | |
| Q4 | Club de Corbas : traces consenties, trois pilotes d'essai, relevés de remorquage ? | — | |
| Q5 | Remorqueur du club (DR400, Pawnee, autre) ? Treuil dès la V1 ? | — | |
| Q6 | Veystralis : dépôt accessible aux membres ? licence ? Quels travaux moteur exactement (liste) ? | — | |
| Q7 | Nom définitif, vérification de marque | — | |
| Q8 | Convention écrite avec IPSA Flight (propriété, licence, vente, bénévoles, SoaringEVO) | — | |
| Q9 | Licence de SoaringEVO (contradiction MIT / « à définir ») | — | |
| Q10 | Produit vendu : logiciel, zones, poste de pilotage, service ? Entité d'exploitation ? | — | |
| Q11 | Publication du code un jour ? | — | |
| Q12 | Budget sur 12 mois | — | |
| Q13 | Responsable d'intégration en l'absence de Mathis | — | |
| Q14 | Compte Fab : à transférer à l'association ? | Compte perso de Mathis pour l'instant | 18/11/2026 |

## 9. Journal des décisions du porteur
- 18/11 : Windows seul, VR secondaire, produit possiblement vendable, appartient à IPSA Flight.
- 18/11 : ASH 31 Mi puis Goat 4 ; Fauconnet après fiche de vol et accord.
- 18/11 : moteur « tout est permis » ; tourner partout, très belle qualité sur bons PC.
- 18/11 : codec de terrain maison, remorquage soigné, niveaux de difficulté, ressenti naturel, anticiper les technologies prometteuses.
- 21/11 : dépôt GitHub privé créé et poussé ; développement du logiciel sur l'autre PC de Mathis.
- 18/11 : dépôt privé réservé aux membres actifs ; branches + PR, Mathis fusionne ; Fab compte perso ; on n'intègre que le nécessaire, optimisé ; **ne pas sous-estimer le Bevy modifié de Veystralis**.
- 21/11 : Mathis délègue la gestion complète du dépôt à l'agent (« c'est toi qui gères à 100 % le repo »). ADR 0002, 0003, 0004 **acceptés** par cette délégation ; restent ouverts pour Mathis : Q2 (PC minimal), Q3 (moitié de la France), Q6 (accès Veystralis), Q13 (responsable d'intégration). Démarrage du logiciel (workspace Rust, cœur sans fenêtre, client Bevy) : le modèle de vol, le planeur affiché et le terrain sont provisoires.
