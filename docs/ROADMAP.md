# Feuille de route du logiciel (21/11/2026)

Tenue par l'agent qui gère le dépôt (délégation de Mathis du 21/11). Statut : **PROPOSÉ** pour tout ce qui est chiffré ; seul l'« état actuel » est un constat. `BIBLE.md` gagne en cas de désaccord.

## 1. État actuel (constat)
- **Cœur testé, sans fenêtre** : repère Lambert-93, atmosphère standard, thermiques sans état, câble de remorquage, difficulté par axes, rejeu bit à bit, IGC/NMEA, instruments MacCready. 73 tests verts, un pas de simulation coûte ~4 µs.
- **Provisoire** : modèle de vol (point-masse énergétique calé sur deux chiffres), planeur affiché (formes simples), terrain (d'essai, pas Lyon), paramètres du câble (hypothèses).
- **Client graphique Bevy** : écrit, compilation en cours sur un portable à mémoire limitée ; rien n'a encore été vu à l'écran.

## 2. Où l'on peut réellement faire mieux que Condor 3
Condor 3 est solide (6 ddl, thermiques à cycle de vie, ondes ; `docs/recherche/10` §1). « Mieux » doit se **démontrer par des mesures**, jamais s'affirmer. Les axes où le projet a un avantage de départ :

| Axe | Pourquoi nous | Preuve à produire |
|---|---|---|
| Atmosphère locale **explicable** | climat sur 30 ans par zone (ERA5), table mois × heure × régime, thermiques liés au sol et à l'ensoleillement | comparaison aux stations Météo-France et à des traces IGC consenties (`08` §4.2) |
| Modèle de vol **ouvert et validé** | chaque paramètre cite sa source, tests de validation avec seuils écrits d'avance | rapport de validation publié avec incertitudes |
| **Remorquage** | cœur multi-corps dès le départ, câble élastique, remorqueur à IA, rupture, largage | relevés d'un vrai remorquage avec le club (Q4, Q5) |
| **Ressenti** | latence, régularité d'image, bruit d'air, turbulence | essai à l'aveugle contre Condor 3, ≥ 4 critères sur 5 (`0005` §6) |
| Outils pour clubs | IGC en entrée et en sortie, NMEA vers XCSoar, rejeu vérifiable, niveaux par axes | formats lus par SeeYou et XCSoar |

Ce qui ne sera **pas** promis : « 50× mieux » (ambition interne, `BIBLE` §1), photoréalisme partout, ou toute fidélité de planeur non contrôlée par un pilote de ce planeur.

## 3. Paquets de travail, dans l'ordre
1. **Voir le simulateur** : compiler `fg-rendu`, corriger les erreurs d'API, valider le rendu par `--capture`. *(en cours)*
2. **Lisibilité de l'air** : cumulus, ciel, affichage des thermiques en mode mise au point, son du variomètre. Un vol doit « se lire » sans mode d'emploi.
3. **Banc n°0 puis n°1** : mesurer images/s, p99 et mémoire sur l'iGPU de ce portable (i7-1165G7) ; c'est la machine la plus modeste du projet, donc la plus instructive.
4. **Cœur 6 ddl (M0)** : remplace le point-masse, tests bloquants de l'ADR 0004 §2.8 (finesse 56 ± 1,5, chute mini 0,47 ± 0,03, phugoïde, inversion de virage). Test de convergence 120/240/480 Hz.
5. **Remorquage complet** : remorqueur à IA, câble branché sur deux corps, rupture, largage, profils de difficulté.
6. **Vrai terrain** : `zonegen` (IGN RGE ALTI, BD ORTHO) pour le corridor Lyon–Pilat, tuiles au format FGT1, banc `bevytiles` contre terrain maison. Dépend de l'accord IGN (action de Mathis).
7. **Climat réel** : extraction ERA5, table mois × heure × régime, épreuve sur 2021–2025 réservées.
8. **Jalon « Lyon vole »** (`PLAN-ULTIME` §2) : démonstration montrable, avec rapport de mesures et de limites.

## 4. Règles de gouvernance que l'agent s'impose
- Une branche et une PR par sujet, squash ; le dépôt n'a pas de protection de branche (offre payante) : la discipline remplace l'outil.
- Aucune fusion sans tests verts ; ce qui n'a pas été compilé ou mesuré est étiqueté comme tel dans la PR et dans le code.
- Toute valeur chiffrée cite sa source ou est marquée **NON VÉRIFIÉ**.
- Rien de définitif sur le planeur ou le cockpit sans documents réels (plans, photos, relevés) ni avis d'un pilote.

## 5. Ce qui bloque et dépend de Mathis
| Besoin | Question |
|---|---|
| Accès au dépôt Veystralis et liste des travaux moteur à reprendre | Q6 |
| PC minimal visé (fixe le seuil CPU/VRAM des bancs) | Q2 |
| Moitié de la France visée | Q3 |
| Convention écrite IPSA Flight, vérification de la marque | Q7, Q8 |
| Accord de l'IGN pour tirer les tuiles WMTS | ADR 0003 |
| Traces IGC consenties, relevés de remorquage, pilotes d'essai du club de Corbas | Q4, Q5 |
