# 0005 — PROPOSITION : codec de terrain maison, remorquage, niveaux de difficulté (18/11/2026)

Statut : proposition, à valider par le porteur. Aucun code avant validation.
Décision du porteur (18/11) : « C 10000 % ok de faire NOTRE codec », objectif « 10× plus de qualité pour 1000× moins de place », ressenti naturel meilleur que Condor 3, remorqué soigné, plusieurs niveaux de difficulté, anticiper les technologies prometteuses.

## 1. Le codec : ce que « 1000× » peut vouloir dire (honnêteté)

On ne compresse pas 1000× des mesures sans perte d'information : la théorie l'interdit. On peut en revanche **ne pas stocker ce que le pilote ne peut pas distinguer**, et **régénérer le reste de façon déterministe**. Trois classes de données, trois règles :

| Classe | Exemple | Règle | Gain réaliste (à mesurer, pas à promettre) |
|---|---|---|---|
| A. Porte la physique | altitude du sol, pente, exposition (portance de pente, déclenchement des thermiques) | Erreur **bornée et garantie** (L∞ en mètres, erreur de pente en degrés), décodage **déterministe sur CPU** | 5–20× face à des tuiles 16 bits brutes (ondelettes/DCT quantifiées + entropie) |
| B. Visuel seul, vu de loin | orthophoto, couleurs de sol | Score perceptuel (FLIP/LPIPS) à 3 altitudes de vol ; décodage GPU autorisé | 10–50× face à des tuiles BC7 ; plus avec synthèse |
| C. Détail fin non mesuré | herbe, haies, texture de champ, rochers | **Synthétisé** par graine + classe d'occupation du sol (BD TOPO, WorldCover) + pente ; rien n'est stocké | c'est ici que « 100–1000× » peut apparaître, sur cette classe seulement |

Le chiffre global « 1000× » est une **cible-étirement** ; le critère de décision est ci-dessous.

## 2. Banc n°2 « codec » (après le banc n°1 terrain)

Sur le corridor Lyon–Pilat, quatre candidats contre une référence :
- Référence : hauteurs 16 bits en tuiles + zstd ; imagerie BC7/ASTC par tuiles.
- Candidat 1 : ondelettes/DCT à erreur bornée + entropie (classe A), AVIF/AV1 intra ou BC7 + résiduel (classe B).
- Candidat 2 : base grossière réelle + **détail synthétisé** conditionné par l'occupation du sol (classe C).
- Candidat 3 (veille, pas de dépendance) : compression de textures neuronale et représentations implicites.

Mesures : taille sur disque, mémoire GPU, temps de décodage par tuile (ms), qualité (FLIP/LPIPS/SSIM à 300 m, 1 500 m, 4 000 m ; erreur de pente ; erreur L∞), déterminisme (même octet sur deux machines). **Adoption si ≥ 10× plus petit que la référence à score perceptuel équivalent, sans dépasser les budgets de fluidité de `09`.** Sinon on garde la référence : elle est déjà bonne.

## 3. Ce qu'on prévoit dès la semaine 1 (pour ne pas se bloquer)

- Format de tuile **versionné** (en-tête : version, classe, borne d'erreur, somme de contrôle) et trait `TerrainSource` / `TileDecoder` : le codec se remplace sans toucher au rendu ni à la simulation.
- Classe A décodée sur CPU, f64-sûre, déterministe ; classes B et C décodables sur GPU.
- Détail synthétisé : graine = (cellule Lambert-93, niveau) → même résultat partout, tout le temps.
- Veille technologique à instruire avant le banc n°2 (affirmations **non vérifiées**, à contrôler à la source) : DirectStorage (décompression GPU), échantillonnage avec retour de tuiles manquantes (sampler feedback), mesh/work graphs DirectX 12, multiplications de matrices coopératives pour réseaux neuronaux, et leur état réel dans wgpu/Bevy 0.20 ; si wgpu ne les expose pas, coût d'une interopérabilité DirectX 12 directe à chiffrer.

## 4. Remorquage (priorité haute du porteur)

Impact d'architecture **dès M0** : le cœur de simulation doit gérer **plusieurs corps rigides et des liaisons**, pas un planeur codé en dur.
- Câble : chaîne masse-ressort-amortisseur (ou liaison élastique à contrainte unilatérale), pas de temps adapté, faible maillon de rupture, largage par le planeur ou le remorqueur.
- Remorqueur : avion jouable ET piloté par une IA qui suit un profil réel (roulage, montée, virages doux, vitesse de remorquage).
- Positions de remorquage haute/basse, turbulence d'hélice, signaux, incident (câble mou, décrochage du remorqueur).
- Plus tard : treuil, élastique ; multijoueur (un pilote dans le remorqueur).
- Validation : relevés d'un vrai remorquage (tension du câble, vitesses typiques) avec le club ; sans mesure, on le dit.

## 5. Niveaux de difficulté (par axes, pas un curseur unique)

Principe : **la physique ne ment jamais** ; la facilité vient de **couches d'aide hors du cœur** (comme un instructeur virtuel). Ainsi le cœur reste déterministe et les classements ne sont comparables qu'à niveau égal.

Axes indépendants : aide au pilotage (virage coordonné assisté, anti-décrochage, anti-vrille) · remorquage assisté (suiveur automatique, câble sans rupture) · sévérité de la météo (turbulence, force et variabilité des thermiques, vent de travers) · informations (traces de thermiques, conseils, vario enrichi) · pannes et conséquences (dégâts à l'atterrissage, champ de sortie, moteur) · règles de compétition.

Profils proposés : **Découverte · Pilote · Compétition · Instructeur (pannes, rotors, onde, bas niveau)**, chacun étant un préréglage des axes, modifiable.

## 6. « Ressenti naturel meilleur que Condor 3 » : comment le mesurer

Le ressenti vient surtout de : latence entrée→image (viser < 20 ms), régularité d'image avant la beauté, bruit d'air et son de décrochage, spectre de turbulence (type von Kármán/Dryden), flexion des ailes, tangage du câble, mouvements de tête et de caméra. **Test à l'aveugle** : trois pilotes de planeur (club de Corbas, s'ils acceptent) volent la même séance sur Condor 3 et sur nous, sans savoir lequel ; notes de 1 à 10 sur cinq critères. Seuil : meilleur sur au moins quatre critères sur cinq.

## 7. Risques

- Le codec est un projet de recherche : il ne doit jamais bloquer « Lyon vole » (d'où le format versionné et la référence simple).
- Un détail synthétisé trop répétitif se voit de haut ; contrôle par score perceptuel et par pilotes.
- Chaque affirmation de gain ci-dessus est une **hypothèse** jusqu'au banc n°2.
- Quelques technologies listées au §3 peuvent être instables ou absentes de wgpu : vérifier avant de les inscrire dans l'architecture.
