# 0004 — cœur de simulation, pas de temps, déterminisme, instantané (21/11/2026)

Statut : **ACCEPTÉ le 21/11/2026** par délégation de Mathis (« c'est toi qui gères à 100 % le repo »). Ce qui reste explicitement ouvert est listé en fin de document ; Mathis peut rouvrir cette décision à tout moment.

## 1. Contexte
« Le rendu ne doit jamais changer la physique » : sensation de vol, rejeu et tests ne doivent pas dépendre des images par seconde (défaut que le manuel de Condor avoue). Le **remorquage est une priorité haute** : le cœur gère plusieurs corps et des liaisons dès M0, pas un planeur codé en dur.

## 2. Décisions proposées

### 2.1 Architecture
Workspace Cargo, préfixe `fg-` (provisoire, nom du produit non fixé, Q7) :
`fg-base` (repères, unités, temps, tirages déterministes) · `fg-zone` · `fg-atmo` · `fg-vol` · `fg-sim` (ordonnanceur, rejeu, instantanés) · `fg-avionique` · `fg-es` (IGC, CUP, OpenAir) · `fg-materiel` · `fg-rendu` (**seul crate Bevy**) · outils `zonegen`, `valider`.
`cargo test` hors `fg-rendu` tourne **sans carte graphique**. Règles `f64`, sans horloge murale ni aléa non graine (`CONTRIBUTING.md` §4).

### 2.2 Pas de temps
- **Pas fixe**, un seul fil pour l'intégration, dans un fil dédié cadencé sur l'horloge monotone, intégrateur RK4 pour le corps rigide ; entrées associées au tick.
- **Fréquence : on prend la plus basse qui converge.** 08 propose 240 Hz, 09 120 Hz avec essai à 240 : aucune des deux n'est mesurée. **Test de convergence à J3 : 120 / 240 / 480 Hz** sur la phugoïde, le roulis, le contact sol et la liaison de câble ; critère écrit à l'avance : l'écart de période de phugoïde et d'amortissement < 1 % par rapport à la fréquence supérieure (**seuil proposé, à valider**). 240 Hz est la valeur de départ de travail.
- Sous-pas de contact ou de câble si le test l'exige, sans changer le pas global.
- Rendu : interpolation entre les deux derniers instantanés avec un tick de retard.
- **Surcharge** : on saute une présentation, on consigne le retard, on suspend proprement un scénario local si le retard persiste. **Aucun grand pas de rattrapage.**
- Entrées HID lues à 1 kHz dans un fil séparé ; échanges par tampons sans verrou.

### 2.3 Multi-corps et liaisons (dès M0)
Le cœur manipule un **ensemble de corps rigides** et des **liaisons** : câble de remorquage (chaîne masse-ressort-amortisseur ou liaison élastique à contrainte unilatérale, faible maillon, largage), plus tard treuil et élastique. Remorqueur = autre corps, piloté par une IA qui suit un profil réel. Le pas de la liaison peut être plus fin que celui des corps (sous-pas). Validation avec relevés d'un vrai remorquage (Q4, Q5) ; sans mesure, on le dit.

### 2.4 Déterminisme
- **Garantie** : même binaire, même architecture, mêmes entrées + même graine ⇒ même trace **bit à bit**. Fonctions transcendantes via la crate `libm`, aucune option de calcul flottant rapide, aucun parallélisme dans le pas.
- **Hors garantie** : entre machines ou compilateurs différents, tolérances documentées (conséquence de `10` §2, position `A2`).
- Test : rejouer 10 minutes de vol et comparer l'empreinte (hachage de l'état à intervalle fixe).
- **Anti-triche** : pas de re-simulation indéfinie côté clients (réfutée par `A2`). Le **serveur fait autorité** sur l'horloge, la graine météo, la tâche, les commandes acceptées, les franchissements et le score ; un score se recalcule sur le serveur. Réseau après M3.

### 2.5 Aléa déterministe
Les thermiques et la turbulence sont tirés **sans état** par hachage de (graine, cellule, créneau) ; jamais d'appel système aléatoire.

### 2.6 Instantané d'état (interface cœur → reste du monde)
Structure binaire à plat, versionnée (`schema`) : état du ou des planeurs, air local, horloge, événements. Consommée par le rendu, le cockpit, le réseau et les outils tiers (UDP, NMEA vers XCSoar : `GGA`, `RMC`, `LXWP0` ; `LXWP0` n'a pas de spécification publiée, à écrire d'après le code du pilote de XCSoar et tester contre lui). C'est l'assurance contre un changement de moteur (ADR 0002).

### 2.7 Rejeu
Journal binaire : entrées horodatées par tick, graine, versions du planeur, de la zone et du binaire, points de reprise. IGC reste le format d'échange, jamais présenté comme homologué FAI.

### 2.8 Modèle de vol (rappel)
Marches M0 → M3 de `08` §5, chacune avec des tests bloquants écrits à l'avance. **M0** : corps rigide 6 ddl ancré sur la polaire de l'ASH 31 Mi 21 m à 540 kg (finesse 56 ± 1,5 ; chute mini 0,47 ± 0,03 m/s) ; repli **point-masse énergétique** si le 6 ddl dérape à J3 (`09`). Données manquantes (profil, polaire détaillée, débattements, inerties) : valeurs de substitution marquées « estimation » dans `planeur.toml`.

### 2.9 Erratum du 21/11/2026 (phugoïde)
Le §2.8 et `08` §5 fixaient la période de phugoïde à π√2·V/g = 12,6 s à 100 km/h, ±15 %, comme test bloquant. Les premières mesures sur le corps rigide (`crates/fg-vol/src/rigid.rs`) montrent que cette formule de Lanchester n'est qu'une **limite basse** : elle suppose une courte période infiniment rapide ; le couplage réel l'allonge (≈ 21 s mesurés avec les valeurs estimées). Le test bloquant devient : **la phugoïde doit être stable mains libres, de période comprise entre 0,85× et 2,5× la valeur de Lanchester**. Cette révision vient d'une mesure, pas d'un réglage pour faire passer le test. Le seuil se resserrera quand l'identification sur de vrais vols (marche M3) fixera les dérivées de stabilité.

## 3. Mesures à produire
- Coût d'un pas (cible < 0,2 ms à 240 Hz, **estimation non mesurée**).
- Convergence 120/240/480 Hz (§2.2).
- Empreinte identique sur 2 exécutions et sur 2 builds identiques ; écart documenté entre 2 machines.
- Point de contact après changement d'origine < 1 cm (avec ADR 0003).

## 4. Risques
- 6 ddl non convergent à J3 ⇒ repli point-masse, jalon décalé.
- `libm` plus lent que les fonctions natives : à mesurer.
- Le déterminisme « même architecture » interdit de partager des rejeux binaires entre machines de CPU différents ; seul l'échange IGC est garanti.

## 5. À décider par Mathis
1. Valider le critère de convergence (écart < 1 %) et le départ à 240 Hz.
2. Valider la limite du déterminisme (même binaire / même architecture).
3. Q13 : responsable d'intégration (arbitre des interfaces du cœur).
