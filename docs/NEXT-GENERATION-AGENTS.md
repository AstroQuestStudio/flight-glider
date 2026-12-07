# Brief commun Codex / Claude — Next Generation
Lire BIBLE.md, TODO.md, NEXT-GENERATION.md, OPEN-ASSETS.md et les ADR avant de coder. AstroQuestStudio est le pilote du projet ; aucune exclusivité d'IPSA Flight. Ne pas rendre public sans NG-01. Pas de mesures/photos dédiées d'appareils réels disponibles.
## Missions
A — NG-02/03/04/05/11/22/33 : SDK, import Blender Python reproductible, ASK21 complet, assets et sources. Préserver licences, hiérarchie, pivots. Aucun remplacement silencieux.
B — NG-12/13/07 : cockpit et instruments, flux local du fil, mêmes événements pour toutes entrées, tests et captures.
C — NG-06/08/15/16 : câble, opérations sol, personnages IK et déterminisme ; tests contact pente/terrain, transitions, annulation et rupture.
D — NG-14/17/18/23 : remorqueurs 6 DDL, IA, trafic, sillage et radio ; références, simulation hors ligne, aucune procédure inventée présentée comme réelle.
E — NG-09/24/25/26/27/28 : profilage, orthophotos, streaming, LOD, mémoire ; bench avant/après, aucune optimisation sans preuve.
F — NG-19/20/21/32/35/36 : salon, expert, académie, aides à la conjugaison, interface, matériel et réseau.
G — NG-29/30/31 : France, packs et aérodromes, météo et visuel, images licites. Corbas/Saint-Auban comme première tranche.
H — NG-01/10/34/37/38 : droits, registre, tests de fidélité, crédits et publication après décision.
## Règles de réalisation
Une tâche = une branche/PR ; coordonner les interfaces avant de modifier des fichiers communs ; ne pas fermer les anciennes tâches sans vérification. Pour chaque lot : état réel initial, hypothèses, patch, test unitaire + intégration, benchmark ou capture si pertinent, source et licence, limitations et preuve de branchement en jeu. Utiliser cargo fmt/check/test selon les crates et exécuter release sur PC cible. Les scénarios doivent rester rejouables ; mettre à jour format/compatibilité si nécessaire. Ni modèle aérodynamique, ni procédure, ni score inventés présentés comme validés. Si les données manquent, proposer un prototype clairement signalé et un plan de validation. Priorité première tranche : ASK21 + Corbas + remorquage intégral + mode salon + bench Iris Xe, puis étendre France et flotte.
