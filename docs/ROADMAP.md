# Feuille de route du logiciel (21/11/2026)

Tenue par l'agent qui gère le dépôt (délégation de Mathis du 21/11). Statut : **PROPOSÉ** pour tout ce qui est chiffré ; seul l'« état actuel » est un constat. `BIBLE.md` gagne en cas de désaccord.

## 1. État actuel (constat, 21/11/2026)
- **Cœur testé, sans fenêtre** : corps rigide à 6 degrés de liberté, atmosphère (thermiques sans état, turbulence, cumulus), remorquage complet (8 remorqueurs sourcés, câble, rupture, largage, panne du remorqueur, décollage au sol), moto-planeur (mât, moteur, pannes), accidents (impact, surcharge, flottement, collision), instruments (MacCready, plané final, IGC, NMEA, variomètre sonore), rejeu exact. **157 tests** verts, un pas de simulation coûte de 2,8 à 21 µs.
- **Client Bevy** : terrain à niveaux de détail, ciel et 256 cumulus, câble, mât et hélice, HUD, captures et banc de performances. Mesuré sur le portable (iGPU) : 152 à 184 i/s à 720p, 95 à 124 i/s à 1080p selon la scène.
- **Données réelles** : relief IGN (RGE ALTI, 132 tuiles, Lyon–Pilat) et climat ERA5 sur 30 ans, téléchargés par scripts (`tools/`), hors dépôt.
- **Provisoire ou approché** : paramètres du modèle de vol (NON VÉRIFIÉS sauf finesse 56 et chute 0,47), vrille approchée, montée en remorquage probablement surestimée, `w*` du climat estimé, couleurs du sol procédurales (pas d'imagerie), planeur et remorqueur en formes simples.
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
1. **Voir le simulateur** : compiler `fg-rendu`, valider le rendu par `--capture`. *(fait)*
2. **Lisibilité de l'air** : cumulus, ciel, son du variomètre *(faits)* ; affichage des thermiques en mode mise au point *(à faire)*. Un vol doit « se lire » sans mode d'emploi.
3. **Banc n°0 puis n°1** *(banc n°0 fait, à refaire à chaque ajout visuel)* : mesurer images/s, p99 et mémoire sur l'iGPU de ce portable (i7-1165G7) ; c'est la machine la plus modeste du projet, donc la plus instructive.
4. **Cœur 6 ddl (M0)** *(fait)* : remplace le point-masse, tests bloquants de l'ADR 0004 §2.8 (finesse 56 ± 1,5, chute mini 0,47 ± 0,03, phugoïde, inversion de virage). Test de convergence 120/240/480 Hz.
5. **Remorquage complet** *(fait, y compris départ au sol)* : remorqueur à IA, câble branché sur deux corps, rupture, largage, profils de difficulté.
6. **Vrai terrain** : relief IGN RGE ALTI du corridor Lyon–Pilat *(fait, voir `docs/recherche/12`)* ; BD ORTHO (imagerie), BD TOPO (bâti, forêts), maille fine autour des aérodromes, tuiles FGT1 et *streaming* *(à faire)*. Le relief est sous Licence Ouverte : l'accord IGN n'est plus bloquant pour lui.
7. **Climat réel** : extraction ERA5 et table mois × classe × heure *(faits, voir `docs/recherche/13`)* ; calage de w* et épreuve sur 2021–2025 réservées *(à faire)*.
8. **Jalon « Lyon vole »** (`PLAN-ULTIME` §2) : démonstration montrable, avec rapport de mesures et de limites. *(les briques sont là ; le rapport reste à rédiger quand l'imagerie sera branchée)*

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
| Accord de l'IGN : seulement pour un usage hors Licence Ouverte (le relief l'est) | ADR 0003 |
| Traces IGC consenties, relevés de remorquage, pilotes d'essai du club de Corbas | Q4, Q5 |
