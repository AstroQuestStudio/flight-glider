# PLAN ULTIME — proposition à valider (18/11/2026)

*Issu de cinq analyses indépendantes (Fable 5.2 `08`, gpt-6.2-astra `09`, ChatGPT architecte et avocat du diable, confrontées dans `10`) et des recherches `01`–`07`. Statut : **proposé** ; rien n'est décidé sans le porteur et l'association. Avant tout code : ADR 0002–0004 (§3).*

## 1. Verdict
Construire. Les cinq analyses s'accordent : **Bevy 0.20.1 comme hôte d'affichage + cœur de simulation Rust hors moteur + terrain/atmosphère écrits par nous, 100 % local, Windows.** « Mieux que Condor 3 » est une ambition interne : Condor 3 a déjà 6 ddl, thermiques à cycle de vie, ondes, soleil. Notre différence démontrable : **atmosphère adaptée à chaque zone et explicable (30 ans de réanalyses), modèle de vol ouvert et validé avec incertitudes publiées, format de planeur reproductible, cockpit réel, outils ouverts aux clubs.**

## 2. Arbitrages retenus
| Sujet | Choix | Pourquoi / source |
|---|---|---|
| Moteur | Bevy `=0.20.1` **non modifié au départ** ; ≤ 2 crates Veystralis recopiées avant M3, chacune après mesure (≥ 10 % de gain sur 3 passages) | `08` (écart mesuré 1,5–2 %), règle de mesure de `09` |
| Terrain | Quadtree CDLOD, grille partagée + atlas de hauteurs, tuiles, repli sur le parent ; **banc n°1 : `bevytiles` contre notre terrain** | `08`, `10` §4 (crate existant à tester) |
| Cœur | Rust `f64`, sans fenêtre, déterministe sur un même binaire (rejeu, tests) ; **pas fixe : on prend la plus basse fréquence qui converge (120/240/480 Hz testés à J3)** ; serveur autoritaire pour le réseau, pas de re-simulation comme anti-triche | `08` `09` A2 C2 |
| Repère | Lambert-93 (natif IGN), courbure à l'affichage ; altitudes ellipsoïdale / IGN69 / pression / sol distinguées | `08` `09` |
| Données | IGN (Licence Ouverte 2.0), Copernicus, ERA5, WorldCover ; **BD TOPO au lieu d'OSM** ; manifeste de licences par couche, `zonegen` refuse l'inconnu | `08` `09` `10` |
| Taille | Socle < 10 Go (hauteur 20–25 m + sols + fond 5–8 m/px) ; standard 2,5 m/px ≈ 5 Go par zone de Lyon ; haute définition par région ; ortho 20 cm jamais partout | `08` `09` `10` |
| Climat | **1991–2020** (norme) + **2021–2025 réservés à l'épreuve** ; table mois × heure × régime + journées analogues ; **flux `sshf` négatif = chauffage (correction de `06`)** | `09`, `10` |
| Thermiques | Sans état (graine, cellule, créneau), formules d'Allen 2006, cycle de vie, potentiel de déclenchement par pente/sol/ensoleillement | `08` `09` |
| Modèle de vol | M0 corps rigide ancré polaire (ASH 31 Mi 21 m : finesse 56 ±1,5, chute 0,47 ±0,03) ; repli point-masse si dérive ; M1 bandes ; M2 souple ; M3 identifié ; chaque marche a des tests bloquants | `08` `09` |
| Planeurs | n°1 ASH 31 Mi (nom générique en interne, « approché » tant qu'aucun pilote d'ASH n'a jugé) ; n°2 Goat 4 (plans domaine public) ; Fauconnet après fiche de vol et accord de l'association | brief, `04` `05` |
| Semaine | « Lyon vole » : **corridor Lyon–Pilat (~60×30 km) détaillé**, banc 100×100 km, ASH 31 Mi 21 m, thermiques de la table climat, pente simple, instruments, export IGC, NMEA vers XCSoar. ~65 % de chances d'être montrable ; ne prouve pas la supériorité sur Condor | `08` `09` |
| Hors périmètre semaine | cockpit 3D, décollage/atterrissage, nuages volumétriques, onde, multijoueur, VR, matériel | tous |
| Cockpit réel | Plus tard (après M3) ; retour d'efforts seulement avec arrêt d'urgence matériel, butées, limitation logicielle | `03` `00-SYNTHESE` |
| Terrain : codec maison (décision du porteur 18/11) | Piste de recherche **sans bloquer la semaine** : format de tuile versionné + trait de décodage ; 3 classes de données (physique à erreur bornée / visuel vu de loin / détail synthétisé) ; adoption si ≥ 10× plus petit à qualité perceptuelle équivalente (banc n°2) | `decisions/0005` |
| Remorquage | Priorité haute : cœur multi-corps et liaisons dès M0 ; câble élastique, remorqueur à IA, rupture, largage ; validé avec relevés du club | `decisions/0005` |
| Niveaux de difficulté | Par axes (aide, remorquage assisté, météo, informations, pannes, règles) ; aides hors du cœur, la physique ne ment pas ; profils Découverte, Pilote, Compétition, Instructeur | `decisions/0005` |
| Ressenti | Mesuré à l'aveugle contre Condor 3 par des pilotes (latence < 20 ms, bruit d'air, turbulence, flexion) | `decisions/0005` |
| Gouvernance | Seuils go/no-go à J7, J30, J45, J90 ; un responsable unique d'intégration ; agents mesurés au taux de tâches intégrées | `10` (C2) |

## 3. Décisions à écrire (agents) puis valider (porteur)
0002 moteur et seuils de bascule · 0003 zone, projection, altitudes, formats · 0004 cœur, pas de temps, déterminisme, instantané. Puis la liste des 25 actions de `10` §5.

## 4. À trancher par le porteur (fusion des questions de `08`, `09`, `10`)
Public de la première démo ? PC minimal visé (iGPU récent, GTX 1650, autre) ? Quelle moitié de la France ? Club de Corbas : traces consenties et pilotes d'essai ? Nom : vérification de marque, ASH sous nom générique ? Veystralis : outils versés dans un dépôt permissif partagé ? Compétences XFOIL/AVL/réanalyses parmi les dix ? Produit vendu : logiciel, zones, poste de pilotage, service ? Entité d'exploitation ? Publication du code ? Responsable d'intégration ? Budget sur 12 mois ?

## 5. Réserves
Chiffres de Condor 3 non vérifiés (fréquence « 500× », zones météo) ; prix des chats ChatGPT sans source ; aspects juridiques (droits des bénévoles, marque) à faire valider par un juriste ; la réponse du chat ChatGPT « physique/atmosphère » n'a pas pu être lue.
