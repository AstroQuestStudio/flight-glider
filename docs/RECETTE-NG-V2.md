# Recette Next Generation V2
Document de travail non certifiant. Chaque PR cite CA/NG/R et joint commit, commandes, logs, capture/vidéo, données de référence, limitations. Aucun résultat supposé réussi.

| Lot | Scénario | Critère d'acceptation proposé |
|---|---|---|
| A | menu LFMX + Corbas + 10 terrains | altitude AD et fréquence officielles datées, conversion ft/m, pas de relief synthétique dans fiche ; test 100% catalogue |
| B | sélection ASK21 et chaque prototype via menu/CLI/replay/LAN | correspondance exacte ou blocage/avertissement explicite ; ASK21 train fixe, absence de commandes non supportées |
| C | cockpit avant/arrière 720p sans HUD | badin/altimètre/vario/compas lisibles à FOV normal, balayage et calibration, tests clic/souris/joystick |
| D | attelage complet du parking au retour remorqueur | traces de phase, 6DDL explicitement activé, contacts, tension et séparation ; aucune téléportation/NaN, pas de collision nominale ; vidéo des personnages et câble |
| E | prévol et erreurs | harnais non attaché, mauvais QNH, aérofreins déverrouillés, mauvais crochet, commandes non vérifiées : pas de faux vert ; événements de refus/annulation |
| F | radio | PTT indépendant pause, message vocal et sous-titres synchrones, fréquence et événements sourcés ; offline, écoute humaine |
| G | trafic | même ID pour rendu/FLARM/radio, trajectoires et alertes déterministes ; nominal + conflit simulé, pas de faux score |
| H | qualité visuelle | captures sans HUD et avec HUD, 720/1080p, jour/contrejour, sol/vol ; aucune régression cadrans, câble ou silhouette |
| I | performance | 5 répétitions minimum ≥60 s + trajet 20 min ; p50/p95/p99/max, 1% low, RAM/VRAM et GPU, même seed/cache ; cible 60 FPS p95 ≤16.67 ms/p99 ≤20 ms, 30 FPS p99 ≤33.3 ms ; objectifs non acquis |
| J | streaming | long trajet >32 km, changement région, hors ligne, réseau dégradé, disque plein, interruption ; pas de perte de collision, file bornée et cache cohérent |
| K | build | Windows/Linux compile/test fg-rendu, smoke GPU réel et rapport, installateur machine vierge |
| L | public | tous droits vérifiés, notices/source correspondante, licence données et historique, choix visibilité explicite |
## Captures obligatoires
Hangar ASK21 avec train au contact, deux cockpits sans HUD, cockpit en contrejour, vrai remorqueur identifié, câble libre au sol, connexion, coureur aile, reprise du mou, départ, montée, largage et retour ; Corbas, LFMX et paysage national ; 10 à 30 s de vidéo pour animations. Chaque capture : commit/seed/config, FPS seulement si mesure, statut nominal ou incident. Les images promotionnelles doivent être des captures du jeu et non des références IA présentées comme jeu.
## Organisation
A avionique/SDK, B opérations/physique, C rendu et visuel, D streaming/perf, E QA/licences. Limiter travail en parallèle sur mêmes fichiers, tests d'intégration sur branche commune avant clôture. Publier matrice par appareil : absent, prototype, branché, testé en jeu, comparé à source, revu humain. Ne jamais présenter la dernière étape comme homologation.
