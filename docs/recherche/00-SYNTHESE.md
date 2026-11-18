# Synthèse des recherches (18/11/2026) — à valider avant toute décision d'architecture

Sources : `01` (marché), `02` (technique), `03` (cockpit), plus les débuts des rapports ChatGPT collés par le porteur. Statut : **propositions**, rien n'est tranché.

## Constats convergents
- **Condor 3 n'est pas un adversaire faible** : thermiques avec cycle de vie, rues de nuages, ondes, 6 degrés de liberté (à confirmer, site fermé aux robots). Les vraies faiblesses sourcées : rendu daté, outillage et modèle de vol fermés, instruments de compétition payants à part, scènes lourdes à fabriquer. Notre avantage doit être **démontré**, pas annoncé.
- **Axes de différenciation retenus** : atmosphère vérifiable (reproductible, comparée à des observations), modèle de vol ouvert **validé sur traces réelles avec incertitudes**, éditeur de planeur par mesures, pipeline de terrain sur données libres, cockpit réel (retour d'efforts, haptique), interopérabilité (IGC, CUP, OpenAir, XCSoar/OGN).
- **Architecture proposée** : cœur physique/météo en Rust pur (déterministe, pas fixe 240–400 Hz, testable sans graphique) + rendu Bevy sur Windows. **Condition de remise en cause** : si le test terrain (100×100 km sur RTX 3080 8 Go) échoue, passer à un moteur de rendu maison sur wgpu en gardant le cœur.
- **Cible** : Windows seulement ; VR non prioritaire (le rapport cockpit recommande la VR : à rétrograder) ; produit potentiellement vendable (licences et marques propres dès le départ).

## Les trois preuves à faire d'abord (ce qui peut tuer le projet)
1. **Terrain** : benchmark Bevy/wgpu sur la machine (temps de trame, VRAM).
2. **Fidélité** : un modèle de vol du Fauconnet qui reproduit la polaire publiée (finesse ~29 à 73 km/h, chute mini ~0,58 m/s à 64 km/h) puis des traces réelles.
3. **Relevés avant découpe** : masses, centrage, inerties, géométrie, courses de commandes, raideur d'aile ; berceau sous le patin avant. **Aucune découpe avant.**

## Réserves
- Les données publiées du Fauconnet divergent (masse à vide 152–155 kg, vitesse de finesse max 73–85 km/h, VNE 180–193 km/h) : fourchettes, pas valeurs. Ne pas utiliser le NACA 4412 de la maquette RC.
- Les recherches d'agents contiennent des sources non toutes vérifiées (ex. publication roumaine de 2026 en `03` §5, prix et couples du retour d'efforts) : à contrôler avant de s'y fier.
- Sécurité : les couples de retour d'efforts proposés (12–20 Nm et plus) sont dangereux sans arrêt d'urgence matériel (STO), butées et limitation logicielle ; à traiter comme exigence de conception, pas comme option.
- Plans : piste du musée d'Angers (liasse A60, inventaire 2008) **non confirmée** ; coordonnées à vérifier sur le site du musée.

## Décisions à demander au porteur
Fuselage seul ou plus ? Retour d'efforts voulu (budget) ? Public (perso / communauté / clubs-écoles) ? Possibilité de voler ou mesurer la cellule avant découpe ? Budget externe ?
