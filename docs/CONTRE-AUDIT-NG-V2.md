# Contre-audit Flight Glider Next Generation V2
08/12/2026 · AstroQuestStudio · base figée 2addbf0e0eedd1e15e567d8751d5644687f4828f
Revue indépendante statique : arborescence 547 entrées non tronquée, métadonnées/résumés des PR #230–254 (25 fusionnées, dont 24 après #230), échantillons ciblés du code courant, banc NG-09 et 11 JPEG effectivement décodés et regardés. Pas de compilation/exécution par le relecteur, pas de validation dynamique ou acoustique ni revue exhaustive de chaque diff. Les tests cités dans les PR sont des résultats rapportés, non reproduits. Ce rapport n'est pas une qualification aéronautique. Pas de notes artificiellement précises sur la physique.

## Verdict
Gros progrès d'architecture, mais le rendu et la preuve d'intégration restent en retard. Une case NG cochée ne signifie pas qualité de production. Interdire la fuite en avant vers 25 appareils ; faire une tranche ASK21 + Corbas + LFMX + cycle complet et démontrer la fidélité des états. Les 44 CA sont des critères de reprise, pas des doublons d'implémentation. Voir TODO.md.

## Rattrapage des PR
| PR | Livré/annoncé | Contre-audit |
|---|---|---|
| 230–231 | roadmap et missions | base de travail |
| 232–233 | gouvernance/registre | vérifier historique et droits réels avant publication |
| 234–236 | SDK/ASK21/fallbacks | seulement deux cellules physiques ; ASK21 estimé |
| 237–238 | câble sol et fil air relatif | progrès code ; recette dynamique et visuelle manquante |
| 239–240 | cycle et banc | options CLI et 8 s de mesure ; recette en jeu |
| 241–243 | gouvernes/clic/instruments | captures 118/122 : cadrans illisibles |
| 244–245 | 6DDL, câble, IK et retour | 6DDL non systématique ; démontrer séquence longue |
| 246 | salon/academie | checklist faux positifs ; double commande non prouvée |
| 247 | orthophoto/LOD/adaptatif | texture array présent, perf p99 encore insuffisante ; ne pas reconstruire ce qui existe |
| 248 | GPL, CI, quarantaine | CI exclut fg-rendu ; 0 quarantaine != tout historique publiable |
| 249–250 | menu/IBL | progrès UI, finition et vrai PBR insuffisants |
| 251 | cinq GLB et manifestes | approximations loft, matériaux aplatis, pas cinq physiques |
| 252 | radio/sillage | squelch + sous-titres, pas parole ; fréquence erronée ; sillage à valider |
| 253 | trafic/cache | orbites cinématiques et mtime ; pas preuve France continue |
| 254 | vitrine et IBL statique | gain GPU rapporté ~1,9 ms ; captures et banc montrent défauts restants |

## Constats démontrés / preuves
- **CA-01** : menu.rs:1823–1840 utilise france_elevation_m, globe_3d.rs:80–109 construit des gaussiennes de massifs. Capture 125 indique LFMX ~2415 m. VAC SIA (cycle 26/11/2026, page APP 01, date 08/08/2024) : ALT AD 1507 ft = 459.33 m et A/A 122.305. https://www.sia.aviation-civile.gouv.fr/media/dvd/eAIP_26_NOV_2026/Atlas-VAC/PDF_AIPparSSection/VAC/AD/AD-2.LFMX.pdf . Erreur ~1956 m. Ne pas en déduire que le moteur de vol partage nécessairement cette altitude ; tester séparément.
- **CA-02/03/23** : fg-avionique/src/radio_fr.rs:45–100 associe 118150 à Saint-Auban et déduit vent arrière/finale d'une hauteur, pas d'un état de circuit. radio_audio.rs:115–137 immats fixes ; :230 PTT KeyP ; keybinds.rs:256 Pause KeyP. Le son est RadioTone/SquelchVoice, pas un enregistrement vocal. Corriger et documenter les sources ; pas d'usage radio réel.
- **CA-04/05** : fg-sim/src/lib.rs:48–60 et :296–300 ne proposent que Ash31Mi/Ask21. session.rs:161–166 affecte Ask21 si choisi. Le reste n'est pas une flotte de physiques dédiées. Constructeur ASK21 confirme train fixe et roues avant/principale https://www.alexander-schleicher.de/en/flugzeuge/ask-21/ ; éviter les invites génériques de rentrée de train. L'affichage « 34:1 à 120 km/h » de 121 mérite vérification polaire/masses (34 confirmé, vitesse exacte à établir par manuel correspondant, ne pas inventer).
- **CA-06** : fg-sim/src/tow.rs:39,57 défaut tug_6dof=false ; fg-rendu/src/main.rs:607 et :653 activation CLI ; session.rs:94–105 propage flags. Une implémentation n'est pas preuve d'utilisation par tous les parcours. Vérifier matrice des chemins.
- **CA-07** : fg-sim/src/training.rs:1192–1234 : any_control_moved suffit à valider harnais + commandes ; airbrake ≤.05 signifie fermé, pas verrouillé ; QNH validé si qnh_adjusted OU AGL >1.5 ; crochet inféré de la phase. La capture 124 montre checklist 4/5 pendant roulage. Séparer états et preuves, gérer refus/départ interrompu.
- **CA-09/11/12** : glb_aircraft.rs:44–104 transforme positions, normales, UV, indices, lit alpha puis classe body/trim/dark/canopy ; pas de conservation complète des matériaux/animations glTF. build_fleet_glb.py:251–338 utilise lofts et gouvernes boîtes. Ne pas appeler cela un appareil exact ni PBR intégral. Corriger inverse-transposée des normales pour transformations non uniformes si utilisées.
- **CA-24** : airfield_view.rs:37–55 cercle/altitude sinusoïdale, pas une simulation aéronef autonome démontrée. Capture 122 alarme FLARM dans un remorquage ; vérifier si conflit vrai ou artefact, notamment filtrage du remorqueur associé. Pas de désactivation générale d'alerte.
- **CA-31/33** : ign_stream.rs:65–95 cache prêt sur deux fichiers et validation taille seule, rename ignoré, curl.exe, :541+ éviction mtime de fichiers sans distinction visible. mtime ne représente pas une LRU d'accès. Risques à reproduire : cache incomplet, course, disque plein, perte de métadonnées ; vérifier le périmètre des appels et la protection des lecteurs.
- **CA-35** : .github/workflows/ci.yml:26 cargo test --workspace --exclude fg-rendu. Les tests locaux fg-rendu rapportés ne sont pas une CI rendu.

## Revue des 11 captures effectivement vues
| Image (docs/images/) | Défaut visible et action |
|---|---|
| [121-menu-verre-hangar-3d.jpg](images/121-menu-verre-hangar-3d.jpg) | planeur visuellement suspendu, fond vide/gris, chevauchement menu/avion, promesse FPS non universelle ; CA-15 |
| [122-cockpit-pbr-ibl.jpg](images/122-cockpit-pbr-ibl.jpg) | cadrans sombres illisibles, LX très schématique, HUD obstrue ciel, fil épais et alarme FLARM ; CA-09/13/14/21/24 |
| [123-flotte-glb-dr400-remorque.jpg](images/123-flotte-glb-dr400-remorque.jpg) | titre DR400 mais HUD Rallye, alerte DECROCHAGE, câble vert, bâtiments répétitifs et forêt saturée ; CA-10/17/18/21 |
| [124-aerodrome-vivant-corbas.jpg](images/124-aerodrome-vivant-corbas.jpg) | appareil non identifiable dans vue poursuite, piste presque noire, accessoires lointains, checklist 4/5 pendant roulage ; CA-07/19 |
| [125-globe-3d-france-verre.jpg](images/125-globe-3d-france-verre.jpg) | côte crénelée, relief caricatural, labels superposés, altitude 2415 m ; CA-01/20 |
| [118-cockpit-3d-winter.jpg](images/118-cockpit-3d-winter.jpg) | ancienne preuve cadrans noirs, défaut persistant |
| [115-alpes-phase2-arbres-pcss.jpg](images/115-alpes-phase2-arbres-pcss.jpg) | forêt répétitive, contraste terrain/arbres et nuages |
| [120-aerodrome-3d-lfmx.jpg](images/120-aerodrome-3d-lfmx.jpg) | terrain procédural générique, pas preuve de fidélité site |
| [24-equipage-au-sol.jpg](images/24-equipage-au-sol.jpg) | ancienne image personnages minuscules ; nouvelle preuve rapprochée nécessaire |
| [95-hud-v2-remorquage.jpg](images/95-hud-v2-remorquage.jpg) | amélioration lisibilité HUD vs 24, mais trop d'overlay et nuages répétitifs |
| [106-textures-bc1-comparaison.jpg](images/106-textures-bc1-comparaison.jpg) | différence BC1 discrète sur cette seule paire ; bâtiment/sol approximatifs |
Ces appréciations sont visuelles, pas des mesures d'exactitude des géométries ni des preuves de bug dynamique. 123 peut être une capture d'incident volontaire ; refaire capture nominale et métadonnées.

## Performance : mesures rapportées, pas reproduites
docs/mesures/banc-ng-09.md, Iris Xe/Vulkan 1280×720. 
| Scène | Moyenne fps | 1% min fps | p99 ms | terrain prêt ms |
|---|---:|---:|---:|---:|
| Corbas sol froid | 101.9 | 47.2 | 20.15 | 15840 |
| Corbas sol chaud | 99.8 | 39.0 | 20.87 | 16241 |
| Corbas vol élevé | 63.7 | 28.6 | 26.20 | 16587 |
| procédural léger | 129.7 | 45.7 | 13.78 | 2221 |
8 s de mesure avec --attendre-terrain (tools/bench_ng09.py:17–81). Étiquettes froid/chaud ne prouvent pas vidage OS ; le chaud ici n'améliore pas le chargement. RSS 2263–2572 MiB pour les scènes Corbas, pics 2379–2606 MiB ; actifs Img+Mesh ne sont pas une mesure VRAM complète. 6DDL/cycle ne figurent pas dans ces arguments. Refaire avec répétitions, scènes nominales et incidents, streaming traversant zones, max/p99/1% low et cache documenté. terrain.rs:910–958 a déjà texture arrays BC1 + fallback ; ne pas prétendre qu'il manque totalement. Mesurer coût upload/dirty pages, mémoire et comparaison FG_SANS_TABLEAU. Optimiser prioritairement opaque/transparence, chargement, ombres/nuages, pas refaire Rust/Bevy sans mesure.

## Suite
1. P0 vérité données + instruments + sélection/type + checklist + radio + preuve de cycle. 2. ASK21 réellement lisible et utilisable, Corbas/LFMX crédibles, modèles/licences vérifiés. 3. Fluidité et robustesse (p99, cache, CI). 4. Finition et expansion après recette. Candidate ASK21 FlightGear/JSBSim https://github.com/MrChillStorm/ASK21 (README annonce comparaison aux polaires/essais ; vérifier licence, variante, données, résultats, pas copier avant audit). Source constructeur prioritaire. Tripo avant le 13/12 estimé : assets non critiques et droits, pas d'achat obligatoire ni de génération présumée.
