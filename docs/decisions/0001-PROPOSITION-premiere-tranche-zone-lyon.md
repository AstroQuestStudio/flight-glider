# 0001 — PROPOSITION : première tranche « zone de Lyon »

*Statut : **proposé, à valider par le porteur et l'association** (18/11/2026). Aucune ligne de code avant validation (règle du projet). Chiffres = **[Hypothèse]** sauf mention.*

## Idée directrice (voulue par le porteur)
Chaque élément du simulateur (atmosphère, thermiques, vent, relief, sol) est **adapté aux données locales de chaque zone géographique** pour coller à la réalité de cette zone et de la saison. On construit donc un **paquet de zone** reproductible, la région de Lyon en premier, puis n'importe quelle autre.

## Paquet de zone (format à définir)
Terrain (MNT en tuiles) + occupation du sol + **climatologie 30 ans par mois × heure × régime de temps** (flux de chaleur, hauteur de couche convective, vent, nébulosité) + carte de déclenchement des thermiques (sol, pente, exposition) + aérodromes/espaces aériens. Sources et licences : `docs/recherche/06-lyon-terrain-et-climatologie.md`.

## Étapes (ordonnées par risque)
0. **Gouvernance (avant tout code commun)** : convention écrite avec l'association IPSA Flight (propriété, licence, vente future, lien avec SoaringEVO) ; vérification du nom (marque) ; consentement/anonymisation pour toute trace IGC personnelle (RGPD).
1. **Pipeline de données Lyon** : MNT + occupation du sol + ERA5 30 ans → premier paquet de zone ; contrôle de cohérence (cartes de thermiques existantes, stations Météo-France).
2. **Cœur physique Rust sans graphique, d'abord sur un autre planeur que le Fauconnet** (consigne du porteur : le Fauconnet n'est pas le point de départ) : l'**ASH 31 Mi** (données publiques, plusieurs configurations 18/21 m et moteur) et/ou un **planeur à plans ouverts** (`docs/recherche/05-…`). Point masse + polaire (réutiliser les crates pures de SoaringEVO après accord), puis éléments de pale ; test automatique sur les polaires publiées. Le Fauconnet vient **après**, quand le format de planeur est éprouvé et que l'association a validé les relevés et la découpe.
3. **Visionneuse Bevy minimale** : terrain de Lyon, vol manuel clavier/manette, thermiques de la zone, réglage du mois et de l'heure ; benchmark 100 × 100 km sur la RTX 3080.
4. **Cockpit branché** : manche/palonnier à capteurs → modèle de vol ; retour d'efforts ensuite, avec arrêt d'urgence matériel.

## Critères de réussite à fixer ensemble (propositions)
Polaire simulée à ± quelques % de la polaire publiée ; distribution mensuelle des vitesses d'ascendance cohérente avec la climatologie et avec des traces témoins ; ≥ 60 images/s sur la machine de référence ; paquet de zone d'une autre région généré sans modifier le code.

## Organisation proposée
Porteur + agents : cœur logiciel. 1 à 2 personnes avec Claude : simulateur/logiciel. Une dizaine de membres pour la physique, en pistes : (a) relevés de la cellule avant découpe, (b) modèle aérodynamique et calage, (c) climatologie/thermiques, (d) électronique du cockpit. Chaque piste livre des fichiers de données/validation, jamais du code sans revue.

## Décisions ouvertes
Validation de l'association avant toute découpe du Fauconnet (cellule rare, appartient à l'association ; il vient après le premier planeur) ; choix du planeur de référence ouvert (`docs/recherche/05-…`) ; licence du dépôt ; nom définitif.
