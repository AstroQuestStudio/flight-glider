# Flight Glider • 80 expériences pour un vol plus fluide et plus vivant

**Instruction pour Claude Code** — Prends en charge la réalisation. Commence par les preuves de mesure et deux gains vérifiables. Utilise ensuite ce document comme catalogue de recherche. L'objectif est de mieux lire l'air, les reliefs et les autres planeurs, y compris sur un PC à mémoire partagée. Préserve les travaux en cours et les réglages du joueur.

Base lue le 30 décembre 2026 à `473a13d868a536f42046350c6fa71d62538a88b2`, branche `claude/clever-babbage-gqhl73`. Les résultats ci-dessous concernent cette base. Actualise les hypothèses si le moteur a évolué. Les références aux fichiers de rendu sont relatives à `crates/fg-rendu/src/`.

## Démarrage

Travaille sur une branche ou un worktree de ton côté. Lis `CLAUDE.md` puis le début de `docs/recherche/GPU-MODESTES.md`. Ne reprends pas les anciens prototypes d'herbe et de forêt. Ils sont déjà intégrés et l'atlas PNG historique a disparu. Le commit `8a085c9122291bb9e0b89128f834af4fde474366` contient seulement les trois outils Python de cette proposition. Il peut être repris indépendamment.

```bash
python -B tools/test_labo_vol.py -v
python -B tools/labo_vol.py
python -B tools/labo_vol.py --graine 7321
```

Le labo contrôle des constantes Rust à l'exécution. En cas de divergence, expliquer et adapter le modèle. Conserver les jeux de référence. **Les 14 tests sont des tests de modèles CPU et de contrat.** Les mesures de temps de rendu, le comportement de Bevy, les captures et l'économie de mémoire physique restent à établir.

| Ordre | Livrable exécutable | Critère proposé |
|---|---|---|
| 0 | Preuve de soumission de forêt, séries A/A, replay à tick fixé | Refuser une fausse victoire avec forêt absente |
| 1 | Supprimer le calcul de mipmaps jeté, borner la sélection de routes et stabiliser les arbres au recentrage | Octets des sorties conservés pour les mips, mêmes cases attendues, aucun changement de LOD causé par la seule translation du repère |
| 2 | Fenêtre de sol par bandes et transferts régulés | Viser −70 % d'octets utiles en ligne droite, aucun trou ni couture, publier aussi les contre-exemples |
| 3 | Comparer les étages d'atlas et le format du ciel | Réduire les pics sans dégrader les contours, les passages près des nuages ou la fluidité |
| 4 | Remorquage, lecture de l'air et analyse après vol | Une séquence jouable et reproductible par ajout, avec témoin sans l'effet |
| 5 | Expériences de rupture selon le profil mesuré | Maintenir une branche de repli, jeter ce qui coûte plus que ça ne rapporte |

Commence par **01, 02, 11, 12, 21, 31 et 32**. Fais ensuite au moins un essai du ciel, un sur la visibilité du pilote et un sur la simulation à portée pédagogique. N'attends pas de carte graphique pour écrire les oracles, les compteurs, les tests de robustesse et les scénarios. Sans matériel, conserve les chemins graphiques candidats désactivables et publie le statut `non mesuré sur GPU`.

### Seuils d'ambition

- iGPU partagé à 1280 × 720, budget p95 de 33,3 ms, p99 de 45 ms. Puis 1600 × 900. Tester aussi le cas où le GPU partage le débit de RAM avec le décodage des photos.
- GPU dédié de 2 à 4 Gio à 1920 × 1080, p95 de 16,7 ms, p99 de 25 ms. Sur la plus mauvaise scène, viser une division par deux du p95 et −30 % de pic graphique, à qualité comparable. Une cible reste une hypothèse tant qu'elle n'a pas passé la recette.
- Sur un PC déjà rapide, conserver la qualité et réduire consommation, bruit et saccades. Publier les joules par minute de vol si mesurables. Conserver la physique à 240 Hz, le même temps simulé, la même latence de commande et les mêmes règles multijoueur.
- Séparer vitesse de rendu, cadence de présentation, images synthétiques, RAM, mémoire allouée par wgpu, mémoire réservée et budget/résidence rapportés par le pilote. Ne pas additionner des gains sur des scènes différentes. Aucun service payant ou crédit GitHub Actions requis.

## Six expériences détaillées

### A • Prouver la présence de la scène

Dans `scene.rs`, les captures attendent la fin de `ForetEnFabrication`, mais le banc `--attendre-terrain` vérifie le terrain seul. Le délai de 300 s peut lancer une mesure incomplète. Le validateur historique cherche une erreur de chargement dans le journal alors que la forêt se fabrique maintenant en tâche de fond. Il ne prouve pas qu'un seul arbre a été soumis.

1. En mode banc forêt uniquement, définir un état prêt après fabrication, installation, stabilisation de la population de référence, disponibilité du pipeline et première soumission de la caméra principale. Attendre 60 images stables puis l'échauffement. Expiration ou compteur indisponible = passage invalide, jamais un succès.
2. Compter dans `foret_gpu.rs::DessinerArbres` les `Skip` et les instances réellement données à `draw_indexed`. Restreindre à la vue testée, ignorer rétroviseur et autres caméras. Corréler par numéro de trame entre monde principal et monde de rendu. Vider les derniers résultats avant de fermer le rapport. Pas de lecture synchrone GPU à chaque image. Un dessin encodé ne prouve pas qu'il a produit des pixels.
3. Ajouter `forest_proof` au JSON de `bench.rs`. Exemple de forme fictif pour un essai de **caméra fixe, forêt dense, population identique**, hors essai qui modifie volontairement la visibilité.

```json
{
  "frames": {"count": 200},
  "forest_proof": {
    "schema": "fg.forest.1",
    "ready_frame": 15, "first_sample": 75, "last_sample": 274,
    "timed_out": false, "sampled_frames": 200, "frames_with_draws": 200,
    "min_instances": 658, "max_instances": 658,
    "unready_frames": 0, "skipped_draws": 0,
    "input_id": "exemple-terrain-meteo-saison",
    "view_id": "exemple-matrice-resolution",
    "population_id": "exemple-ensemble-de-cles"
  }
}
```

Les trois identifiants sont dérivés des entrées réellement utilisées, de la caméra et des identités d'arbres triées. Interdire les chaînes fixes de l'exemple. `tools/preuve_foret.py A.json B.json` contrôle ce contrat en complément du banc initial. Le producteur Rust reste à écrire. Pour un essai de culling, comparer l'ensemble visible contre un rendu de référence par ID et les zones d'image, car le nombre d'instances soumises peut légitimement varier.

### B • Réutiliser le sol déjà calculé

`ground_detail.rs::composer_fenetre` couvre 1 024 m de côté. La photo à 50 cm utilise 2 048² texels et la carte d'occupation 1 024² en RGBA8. Un pas de 128 m correspond à 256 et 128 texels. La fenêtre est active sous 600 m sur cette base.

**Gain exact à chercher avant le prototype** — `Ortho::chunk_texture_shaded` calcule une chaîne RGBA8. `composer_fenetre` ne conserve que le niveau 0 puis `toits_tuiles::image_depuis_rgba` génère une deuxième chaîne avec son propre filtrage sRGB. Extraire une voie niveau 0 seul. Garder la seconde chaîne et les conventions d'échantillonnage. Éviter la réservation de la queue inutile. À 2 048², elle représente 5 592 404 octets de données intermédiaires calculées par reconstruction, pas nécessairement autant de RSS en moins.

**Prototype** — Cache circulaire 8 × 8 de pages de 128 m en coordonnées monde signées. Index physique par reste euclidien. Réutiliser les surfaces GPU et le matériau. Une page porte coordonnées absolues, génération de terrain, versions de toutes ses sources et drapeau prêt. Une arrivée de données invalide les pages qui la recouvrent, y compris la bande de fondu et les voisins dépendants. Les changements d'origine de rendu laissent ces clés intactes.

| Déplacement avec sources stables | Pages entrantes | Octets utiles photo BC1 avec mips + occupation |
|---|---:|---:|
| Aucun | 0 | 0 |
| 128 m sur un axe | 8 | 873 976 |
| 128 m sur les deux axes | 15 | 1 638 544 |
| 512 m sur un axe | 32 | 3 495 352 |
| Téléportation hors fenêtre | 64 | 6 990 520 |

Le modèle suppose une texture BC1 avec blocs 4 × 4, une carte d'occupation sans mip et la reconstruction des petits niveaux à partir de 16² inclus. Il exclut bordures, alignement, copies intermédiaires, synchronisation et double résidence. Valider séparément `--sans-bc`. Les 4 000 mouvements du test vérifient les clés, pas le contenu des photos.

Conserver les UV logiques pour la pondération de bord. Pour les lectures physiques, appliquer la rotation de fenêtre aux coordonnées, avec dérivées prises avant enroulement. Contrôler la phase de chaque mip et la couture à l'enroulement. Un mip trop petit pour garder le même décalage entier peut demander un échantillonnage explicite ou un retour au parent. Comparer les pages stables bit à bit au calcul complet, y compris coordonnées négatives, lisières et arrivée tardive de tuiles. Publier ensemble l'offset, l'occupation et la couleur. Si une zone est incomplète, conserver le parent cohérent.

### C • Routes avec recherche locale exacte

`routes_view.rs::autour` filtre toute la table `a_poser` et trie les manquantes alors qu'il en prend ensuite deux, sauf à l'initialisation. Cases de 500 m, portée de 2 500 m, marge de conservation de 300 m. Chercher dans la case courante et cinq de chaque côté, soit au plus 121 clés. Test fin inchangé en 3D sur le centre. Garder la suppression à 2 800 m, la stricte inégalité d'entrée et la politique d'initialisation comme dans le témoin. En valeur absolue de la hauteur relative au terrain ≥ 2 500 m, aucune entrée nouvelle. Les anciennes doivent encore être évincées selon la marge.

| Données synthétiques, 180 pas, graine 301226 | Clés parcourues en référence | Sondes locales | Rapport des comptes |
|---|---:|---:|---:|
| 87 cases occupées | 15 660 | 21 780 | 0,719× |
| 1 416 cases | 254 880 | 21 780 | 11,702× |
| 22 845 cases | 4 112 100 | 21 780 | 188,802× |

Ces nombres comparent deux types d'accès, sans leur attribuer le même prix. Mesurer le CPU Rust par carte. Garder le parcours simple pour les petites tables. Affecter un ordre de départage identique aux deux variantes avant de comparer. Les tests Python tranchent par coordonnées, le HashMap d'origine ne le garantit pas. Prototyper ensuite, dans un autre commit, la disparition du pic de travail au premier chargement ou après saut.

### D • La forêt doit survivre au changement d'origine

`main.rs::recenter_origin` recale le repère au-delà de 6 km. Les deux shaders `foret_proche.wesl` et `foret_imposteur.wesl` calculent un aléa de bascule et la phase du vent à partir du pied déjà recentré. Même point de vue physique, nouvelle origine, décision de LOD potentiellement différente. Dans un modèle f64 sans TAA, rayon par défaut de 130 m, 10 000 arbres répartis uniformément en rayon dans la seule bande 100–130 m, le choix change pour 2 713 arbres avec la graine 301226, et 2 630 avec 7321. Ce test indique une sensibilité. Il ne mesure pas un taux de défaut à l'écran.

Proposition à coût géométrique nul si l'audit des consommateurs le confirme. Tirer un octet stable depuis `Arbre.case` et un sel réservé via `tirage`. L'écrire dans l'octet 3 actuellement constant du tableau `teinte`. Près, le récupérer dans les bits hauts de `MeshTag`. Loin, lire `s.teinte.a` en Unorm8 et retrouver l'entier par arrondi. Garder l'alpha du feuillage et les trois composantes RGB intacts. Dériver deux suites distinctes pour le seuil et la phase en fonction de la même clé. Une corrélation visible entre vent et distance de bascule invalide le choix. Si l'octet est utilisé ailleurs ou trop grossier, conserver des graines séparées.

Le même arbre doit toujours choisir exactement un propriétaire entre maillage et imposteur aux deux côtés de la transition, avec et sans TAA. Comparer origine seule qui change, caméra fixe, même tick, vent activé et désactivé, même trame de bruit. Aucun trou, doublon ou saut de phase. Refaire en franchissant le seuil à vitesse de vol.

### E • Budget de forêt à silhouette préservée

Le gros poste est désormais l'atlas, devant les 24 octets par instance. Huit essences × trois variantes × 64 directions = 1 536 vues. Mips jusqu'à une case de 4 × 4. BC3 pour couleur et couverture, BC5 pour normales. Dimensionnement des deux atlas seuls.

| Côté par vue, couleur / normale | Octets | Économie logique |
|---|---:|---:|
| 128 / 128 | 67 092 480 | Référence |
| 128 / 64 | 41 926 656 | 24 Mio |
| 64 / 64 | 16 760 832 | 48 Mio |

Tester d'abord `128 / 64`. Réduire les vecteurs en les pondérant par la couverture, renormaliser, surveiller la variance spéculaire et le contre-jour. Garder les mêmes coordonnées normalisées, recalculer les marges de bord selon chaque atlas. Éviter le mélange d'une case avec une autre au dernier mip. La silhouette couleur reste définie à 128 mais le relief lumineux peut perdre en finesse. Comparer en rotation, au lever du soleil et hors saison. Ne pas cumuler les deux économies du tableau. Réduire les instances de 24 à 16 octets économiserait seulement 0,8 Mo à 100 000 arbres, sauf autre intérêt mesuré.

### F • Répartir les bits des nuages selon l'erreur visible

`ciel_vol.rs` maintient trois panoramas. Chacun a une texture RGBA16F et une distance R32F. `ciel_compose.wesl` lit cette distance sans filtrage linéaire et affine la direction deux fois. Une réduction à deux octets par distance économiserait 3 / 6,75 / 12 Mio en léger / moyen / élevé ou ultra. La portée de 80 km dépasse la valeur finie maximale d'un flottant 16 bits en mètres bruts.

| Distance en m | Premier code | Pas en m |
|---|---:|---:|
| 0–300 | 0 | 1/64 |
| 300–560 | 19 200 | 1/16 |
| 560–1 120 | 23 360 | 1/4 |
| 1 120–2 048 | 25 600 | 1 |
| 2 048–80 000 | 26 528 | 2 |

65 505 codes utilisables. Réserver les 31 restants. En entrée, traiter explicitement les valeurs invalides. Garder la distance du milieu de couche lorsque le rayon est transparent, car elle participe à la parallaxe. Le labo teste tous les codes et tous les milieux de pas. La variante en segments accepte jusqu'à 1 m d'erreur absolue au loin, contre environ 0,61 m pour une répartition uniforme de 0 à 80 km.

Modèle réduit de point fixe avec translation latérale de 250 m, image haute de 1 080 px et angle vertical de 60°. L'écart est `f × 250 × |1/z − 1/z_quantifié|` avec `f = 540 / tan(30°)`. Sur le domaine 200–80 000 m, maximum du modèle de 0,0932 px contre 3,5501 px pour le 16 bits uniforme. À partir de 80 m, 0,2854 px contre 21,8214 px. Ces chiffres comparent deux candidats 16 bits. Le témoin actuel est R32F. L'équation ne couvre ni le mélange de panoramas, ni les occultations, ni les discontinuités de densité, ni le choix de texel après reprojection.

Tester la capacité réelle de lecture et écriture sur chaque adaptateur. Essayer R16Uint si disponible en stockage, sinon regrouper deux codes dans un mot R32Uint, avec un seul écrivain par mot, alignement de bande et traitement de bord. Vérifier les barrières uniformes en compute. Refuser toute course entre deux demi-mots. Repli R32F pour zoom, proximité, entrée dans le nuage ou coût ALU trop élevé. Mesurer la mémoire transitoire en plus des octets théoriques.

## Catalogue de 80 expériences

Les numéros servent à suivre les essais dans les commits. Les six études précédentes détaillent plusieurs de ces numéros. Commencer par les plus rentables. Une expérience qui perd documente la limite et laisse intact le chemin de référence.

### 01–10 • Mesurer le vol réel du moteur

01. **Preuve de forêt.** Produire et contrôler le contrat A. Injecter retrait d'atlas, pipeline indisponible et vue vide. Aucun des trois ne doit générer un succès.
02. **Rejeu graphique déterministe.** Réutiliser `fg-sim/src/replay.rs` avec une piste latérale pour caméra, FOV, météo, saison, jitter, heure d'animation, résolution, empreinte des données et événements de streaming. Conserver le format du cœur. Comparer les empreintes des états par tick.
03. **Deux horloges.** Pour les comparaisons visuelles, quatre ticks de 240 Hz par image de 60 Hz. Pour la fluidité réelle, mesurer le temps mural et le retard de simulation sans ralentir le monde. Contrôler les shaders basés sur le temps réel.
04. **Référence A/A.** Relancer le même binaire avec deux étiquettes. Estimer le bruit de mesure avant de fixer un seuil de gain. Autoriser les binaires identiques uniquement en mode témoin explicite.
05. **Enregistreur des pires images.** Tampon circulaire de quelques secondes avec décodages, créations de ressources, attentes, pages reçues et passes GPU. Sauver les événements entourant les dix plus gros à-coups, hors chemin critique.
06. **Mesure de latence.** Tracer entrée → tick → extraction → soumission → présentation. Indiquer quelle étape est réellement mesurée. La présentation logicielle ne mesure pas l'allumage du pixel.
07. **Comparaison par objet.** Passe de validation hors profil de performance avec identifiants de câble, planeurs, cadrans, piste, cimes et routes. Mesurer pixels perdus, trous et épaisseur. Ignorer les différences de ciel pour les tests de lisibilité du vario.
08. **Séquences temporelles.** Réutiliser `--capture-film` et `--capture-glisse` pour détecter apparition brutale, scintillement et traînées. Compenser le mouvement avant comparaison, exclure les zones nouvellement découvertes.
09. **Diagnostic par variation.** Changer séparément définition interne, nombre de triangles, qualité des ombres, portée, transferts et microdétail. Relever les pentes et les interactions sur les deux facteurs dominants.
10. **Profils par matériel.** Classer les essais par GPU, pilote, API, RAM, alimentation, résolution, taille de cache et régime thermique. Ne réutiliser une sélection automatique qu'avec le même matériel et une possibilité de retour manuel.

### 11–20 • Sol, photos et données du territoire

11. **Niveau 0 sans chaîne jetable.** Étude B. Exiger une égalité octet par octet sur les textures finales pour une série de tuiles avec et sans données fines.
12. **Fenêtre circulaire.** Étude B. Mettre à jour bandes et coins une seule fois. Mesurer les octets réels en plus des octets utiles.
13. **Journal spatial des arrivées.** Remplacer l'invalidation globale de `TUILES_FINES` par un journal borné de rectangles et de versions. Une tuile lointaine ne doit provoquer aucune recomposition locale. Débordement du journal → réévaluation complète.
14. **Transferts par échéance.** Dans `couches.rs`, tester des plafonds d'octets et de temps. Classer les mips parents manquants avant les détails. Autoriser au moins un progrès si une couche dépasse le quota.
15. **Emplacements versionnés.** Associer `image, couche, génération` à chaque copie en attente. Abandonner les anciennes écritures après réaffectation. Reproduire une arrivée tardive après demi-tour.
16. **Libération de tableaux.** `terrain.rs::release` rend la couche à la liste libre. Essayer de libérer les tableaux entièrement vides sous pression après délai de grâce, avec identifiants stables et retrait des copies en attente. Suivre le pic du deuxième circuit.
17. **Préchargement de spirale.** Le code demande déjà neuf cellules plus la visée. Apprendre en ligne durée et dérive du tour. Épingler les pages demandées au tour précédent qui seront revues au même secteur angulaire. Comparer à LRU à mémoire égale sur quatre tours, inversion et départ en transition.
18. **Couloir d'arrivée.** Précharger les textures d'une piste, ses seuils, ses repères latéraux et les reliefs qui se projettent devant elle. Annuler les priorités sur changement de terrain ou remise en altitude. Mesurer le temps jusqu'au premier seuil net.
19. **Terrain intermédiaire toujours disponible.** Charger d'abord un parent cohérent et ses marges. Autoriser l'enfant après altitude, couleur et voisinage disponibles. Masquer les fissures par raccord de niveaux. Couper réseau et vider le cache fin à mi-parcours.
20. **Détail indépendant de la vue.** Précomposer en espace monde les mélanges lents de culture, humidité et albédo. Conserver l'éclairage, l'angle et le spéculaire dans la passe courante. Compter les réemplois avant de réserver une nouvelle texture.

### 21–30 • Villes et relief affichés à coût maîtrisé

21. **Routes en 121 sondes au maximum.** Étude C. Chemin adaptatif fondé sur la mesure CPU du seuil de rentabilité entre balayage et recherche locale.
22. **Deux minima en ligne.** Quand le budget est deux, garder les deux meilleures cases pendant le parcours. Remplacer le tri complet uniquement dans ce cas. Tester égalités et coordonnées négatives.
23. **Sauts sans pic.** Remplacer `usize::MAX` au vidage des routes par des éléments grossiers disponibles dès la première image et une construction étalée. Conserver un mode chargement complet pour les captures de référence.
24. **Chaussées à erreur projetée bornée.** Le pas de 3 m peut devenir adaptatif sur ligne droite. Conserver les ruptures de pente, bordures et abscisses curvilignes pour les pointillés. Tester descente rasante et virage serré.
25. **Marquages analytiques filtrés.** Calculer la couverture d'un tiret par son empreinte écran et la dérivée de l'abscisse. Traiter le passage à moins d'un pixel sans clignotement ni épaississement arbitraire.
26. **Occlusion du terrain par secteurs.** Construire une pyramide des bornes d'altitude. Pour rejeter un groupe, comparer le haut maximal des objets à une borne inférieure d'horizon occultant sur toute leur ouverture. En cas d'incertitude dessiner. Valider contre les identifiants du témoin.
27. **Occlusion GPU rentable par vue.** Essayer un Hi-Z conservateur si la profondeur existe déjà. Désactiver en ciel ouvert si le coût dépasse les pixels économisés. Invalider l'historique à chaque saut et traiter la convention de profondeur utilisée.
28. **Quartiers à silhouette garantie.** Déjà groupés au loin, les bâtiments peuvent céder la place à des îlots simplifiés. Conserver clochers, châteaux d'eau, zones dégagées et silhouettes de référence. Mesurer erreur de contour et triangles par km².
29. **Géométrie commune aux repères.** Tester des prototypes placés par instance pour poteaux, pylônes, voitures et arbustes, avec variation de couleur et orientation. Compter les matériaux et appels de dessin avant de remplacer les regroupements existants.
30. **Rendu subpixel des repères fins.** Expérimenter une couverture analytique pour les fils et antennes. Le contraste décroît avec l'aire projetée. Interdire l'apparition de faux obstacles au-delà de la distance lisible du témoin.

### 31–40 • Forêt et cultures

31. **Graine indépendante de l'origine.** Étude D. Vérifier la phase du vent, le seuil proche et le fondu lointain sur deux recentrages successifs.
32. **Normales à définition indépendante.** Étude E. Conserver la couverture à pleine définition et abaisser d'abord les seules normales. Repli immédiat si le bois change de luminosité entre deux vues.
33. **Cache de génération Rust.** Clé par version, format, mois, espèce, variante et paramètres. Sauver atomiquement les données GPU prêtes à charger avec longueur contrôlée. Tester fichier partiel, mois différent, cache plein et repli sans compression.
34. **Génération par demande.** Produire d'abord les essences du secteur initial, puis les silhouettes détaillées les plus utiles. Réserver les emplacements et garder une identité stable. Mesurer première forêt utilisable et durée de concurrence avec le terrain.
35. **Forme de l'imposteur.** Extraire une enveloppe conservatrice de la couverture, dilatée pour vent, mips et filtrage. Comparer quad, octogone et enveloppe de plusieurs vues. Survol oblique obligatoire pour repérer les branches coupées.
36. **Forêt lointaine continue.** Exploiter les mesures de canopée pour une surface de massif. Conserver les arbres individuels près des lisières, clairières, crêtes et pistes. Comparer les silhouettes sous soleil rasant. Ne pas aplatir les haies isolées.
37. **Dessins groupés par blocs de cellules.** Dans `foret_gpu.rs` comparer buffers par cellule et sous-allocation dans une arène, avec plages libres et génération. Tester balayage de caméra et pression mémoire avant le multi-draw indirect.
38. **Réemploi des liaisons.** `grouper` crée un bind group à chaque préparation concernée. Le conserver tant que vues de textures, buffer effectif, offsets et layout restent valides. Une mutation des valeurs dans le même buffer ne nécessite pas automatiquement une nouvelle liaison.
39. **Un travail par brin survivant.** Les 303 755 candidats représentent 1 518 775 sommets logiques à la densité de référence. Comparer le shader actuel, le rejet conservateur par bouquets et une passe compute qui compacte des identifiants de 32 bits. Mesurer le coût de la liste de 1 215 020 octets au pire et celui du second passage.
40. **Écarter tôt les cultures hors champ.** Construire un test majorant le déplacement aléatoire, le rabattement sur les rangs, le vent et la hauteur. Placer ce rejet avant les lectures de parcelle et les fonctions trigonométriques, avec repli si les bornes sont inconnues. Vérifier les derniers brins au bord de l'image.

### 41–50 • Ciel, météo et lumière

41. **Distance en segments.** Étude F. Implémenter le codec CPU puis le vérifier contre WESL, bornes de pas incluses. Tester aussi la voie R32F native.
42. **Panorama cohérent par secteurs.** Un cycle de 64 bandes prend 2,13 s à 30 images/s. Publier chaque secteur avec son point de vue, sa date et ses marges. Favoriser regard, rotation de tête et bord des nuages. Fixer un âge maximal pour l'arrière.
43. **Deux panoramas et une petite réserve.** Remplacer le troisième panorama par des bandes temporaires uniquement si les deux historiques restent valides jusqu'à la fin des fondus locaux. Forcer les rotations rapides pour détecter tout écrasement prématuré.
44. **Sauts dans le vide en altitude.** Le shader saute déjà des cases vides en 2D. Ajouter des bornes verticales conservatrices et leurs marges de cisaillement. Ne jamais ignorer pluie, glace ou enclume. Comparer le nombre de lectures de densité par rayon.
45. **Réutilisation du trajet vers le soleil.** Préparer une grille de transmittance à basse fréquence transportée par le vent. Raffiner les bords et les zones à fort gradient. Invalider au changement rapide d'éclairage. Comparer au calcul complet.
46. **Nuages selon l'incertitude.** Augmenter le budget lorsque deux projections divergent ou qu'une nouvelle cellule apparaît. Préserver une référence fixe et tracer le coût de la recherche d'erreurs.
47. **Bruit bleu spatiotemporel.** Le shader utilise déjà un décalage R2. Comparer une séquence de bruit bleu bornée et générée localement. Évaluer la variance en mouvement, y compris sans TAA. Abandonner si le grain devient visible dans les cirrus.
48. **Sonde du ciel déclenchée par changement.** Après la chauffe, le code utilise une période de 30 images. Comparer à un budget en secondes avec déclenchements sur variation de soleil, couverture, exposition ou éclair. Plafonner l'attente, y compris à 20 FPS.
49. **Ombres fixes et mobiles.** Essayer une carte statique réutilisée sur les zones stables et une couche dynamique courte. Invalidation locale à l'arrivée des bâtiments, changement d'angle ou animation. Inclure la mémoire supplémentaire dans le verdict.
50. **Concordance nuage–ombre–ascendance.** Tracer la même identité météo, sa naissance, sa dérive et sa dissipation dans les trois systèmes. Unifier les dates de référence. Conserver le décalage physique entre source et nuage lorsqu'il est modélisé.

### 51–60 • Affichage, contrôles et adaptation matérielle

51. **Politique Vulkan / DX12.** Lancer le même binaire standard avec `--test api`. Vérifier le backend obtenu, l'identité de la carte et le pilote. Conserver automatique en cas d'égalité. Enregistrer un choix modifiable par l'utilisateur sans refaire le test à chaque lancement.
52. **Cockpit à définition native.** Comparer scène entière native, seuls instruments natifs et cockpit natif complet. Respecter profondeur, verrière, reflets, exposition et masquage du câble. Mesurer aussi la mémoire des nouvelles cibles.
53. **Carte des détails à protéger.** À partir des identifiants visibles, protéger cadrans, planeurs, horizon, piste et fil de laine. Réduire les calculs sur le ciel lisse ou les zones à faible contraste. Toujours tester le planeur périphérique en virage. VRS seulement si la chaîne l'expose.
54. **Contrat de mouvement commun.** Vérifier les vecteurs de la tête, du planeur, des ailes flexibles, des feuillages et du monde recentré. Sur les matériaux sans prépasse appropriée, étudier un masque de rejet de l'historique ou une passe dédiée. Détecter les désocclusions.
55. **Reconstruction par étapes.** Natif et SMAA en référence. Comparer 85 % puis 75 % par axe avec reconstruction spatiale, temporelle et, si compatibles, FSR, XeSS-SR et DLSS Super Resolution. Un seul résolveur temporel actif. Chiffrer ses buffers, sa latence et le rendu des aiguilles. Ne pas imposer une DLL au binaire standard.
56. **Boucle de résolution stable.** Utiliser les temps GPU retardés et une hystérésis. Si le CPU limite, préserver la résolution. Éviter les changements pendant la courte finale lorsque les budgets le permettent. Tester la stabilité des mips et de la netteté.
57. **Définition périphérique en réalité virtuelle.** Expérience séparée une fois la stéréo disponible. Partager visibilité conservative, ombres et atmosphère entre yeux. Garder les occultations et les profondeurs propres à chaque œil. Tester en vision latérale sans suivi du regard.
58. **Préparation des pipelines.** Collecter localement les variantes utilisées sur remorquage, passage sous nuage et atterrissage. Préparer les premières en tâche de fond. Distinguer compilation froide et images en vol. Borner le cache et gérer le changement de pilote.
59. **Plan de mémoire par durée de vie.** Tracer les premières et dernières lectures des cibles, dont le rétroviseur. Réutiliser les surfaces compatibles qui ne se chevauchent pas, selon les garanties du moteur. Tracer les allocations temporaires lors du passage du menu au cockpit.
60. **Ordonnanceur global.** Routes, végétation, ciel, photos et bâtiments ont chacun un coût. Donner la priorité au visible sous échéance et un quota minimal au reste. Tester le cumul des tâches sur une arrivée en zone urbaine. Ralentir d'abord les tâches spéculatives, jamais les commandes.

### 61–70 • Ressentir et comprendre l'air

Ces propositions concernent un simulateur de divertissement. Conserver les modèles expérimentaux explicitement identifiés. Ne pas transformer une heuristique en vérité météorologique.

61. **Un même champ de vent.** Lire une version datée du vent simulé pour chaussettes de piste, végétation, poussière, dérive et audio. Réutiliser une grille en espace monde pour le décor. Comparer à des requêtes directes et mesurer le coût CPU.
62. **Rafales qui traversent l'aile.** Expérimenter plusieurs échantillons corrélés le long de l'envergure. Dans un premier temps, enregistrer le différentiel et le comparer aux moments du modèle de vol. N'ajouter de force qu'après validation, sans compter deux fois la turbulence.
63. **Mémoire d'ensoleillement du sol.** Tester une variable lente par zone, influencée par orientation, culture, humidité et ombres mobiles. Observer la persistance après passage sous un nuage. Définir les paramètres comme réglages de jeu jusqu'à validation indépendante.
64. **Cycle de vie des indices.** Les oiseaux et la poussière existent déjà. Tester une relation imparfaite avec les ascendances, dépendante de leur phase. Éviter des marqueurs infaillibles. Mesurer le taux d'indices sans gain et le taux de thermiques sans indice.
65. **Dérive par tranche d'altitude.** Comparer un cœur vertical, un cœur incliné et un cœur qui se fragmente. Tracer le centre réel de la simulation après vol. Produire un cas sans vent et un changement de sens du vent avec l'altitude.
66. **Rencontre de versants.** Calculer hors ligne des candidats de convergence ou de décollement du flux par secteur de vent. Tester l'absence de discontinuité au changement de tuile et de direction. Garder le modèle expérimental derrière un réglage.
67. **Onde et rotor observables.** Proposer un scénario pédagogique lié au relief où nuage, oscillation, zone turbulente et masse d'air partagent une phase définie. Valider le scénario séparément de toute prétention de prédiction réelle.
68. **Remorquage vivant.** Conserver la correction de vitesse air. Enregistrer flèche du câble, tension, position dans le sillage et réponse du planeur. Une représentation visuelle du câble peut être plus fine que le solveur si ses extrémités et sa longueur restent cohérentes.
69. **Son procédural du planeur.** Piloter le souffle par vitesse air, position de l'aérateur, dérapage et aérofreins. Ajouter vibrations du train sur raccords. Synthèse locale, limiteur et contrôle de niveau. Tester l'audibilité de la radio et du variomètre.
70. **Retour tactile optionnel.** Unifier les événements de roulage, traction du câble, buffeting et commande. Plafonner l'intensité, détecter les périphériques, fournir un arrêt immédiat. Vérifier qu'un périphérique débranché ne bloque jamais la simulation.

### 71–80 • Des fonctions que les pilotes remarqueront

71. **Rejouer les vingt dernières secondes.** Créer des instantanés périodiques incluant météo, remorqueur et état du générateur aléatoire. Restaurer puis rejouer les commandes pour retrouver la même empreinte. Préserver le vol initial dans une branche de rejeu locale.
72. **Deux décisions dans le même air.** Depuis un instantané, comparer deux entrées en thermique ou deux trajectoires. Le champ atmosphérique doit dépendre des coordonnées et du temps communs. Expliquer les écarts de gain, distance et durée sans prétendre qu'une stratégie est universelle.
73. **Débrief du centrage en 3D.** Afficher la trajectoire dans le repère sol puis dans la masse d'air, par tour et tranche d'altitude. Séparer vérité interne du moteur, reconstruction à partir des instruments et intuition du pilote.
74. **Instructeur explicable.** À chaque remarque vocale associer un instant, une observation, une incertitude et un extrait de rejeu. Supprimer les répétitions. Vérifier si le conseil arrive avant ou après la manœuvre et permettre un mode silencieux.
75. **Modes d'apprentissage et de compétition étanches.** L'instructeur peut exploiter la vérité interne en exercice guidé. Le mode strict reçoit exclusivement ce que permettent les instruments simulés et les indices visibles. Vérifier l'absence de données cachées dans les messages réseau.
76. **Vol fantôme à partir d'une trace fournie.** Importer un IGC local avec consentement. Segmenter les lacunes. Afficher l'incertitude d'attitude et de vent, car une trajectoire ne donne pas les commandes réelles. Comparer des portions communes par distance.
77. **Parcours d'entraînement reproductibles.** Générer des cartes de défi combinant état du ciel, niveau d'assistance et portes de passage. Partager la graine, les versions et l'empreinte du scénario. Tester hors ligne et sur deux machines.
78. **Monde multijoueur sobre.** Partager les paramètres déterministes et les corrections nécessaires. Interpoler les objets distants selon leur importance à l'écran. Ne jamais retarder le planeur local pour une tuile ou une animation décorative. Vérifier les divergences au replay.
79. **Mode terrain local.** Préparer une zone, ses sources autorisées et sa qualité dégradée avec inventaire des manques. Interrompre le réseau pendant le départ puis retrouver les mêmes repères. Conserver provenance, attribution et licences des données.
80. **Étalonnage jouable.** Transformer le test de performance en un vol court reproductible. Résultat lisible par le joueur avec la scène la plus coûteuse, le profil stable, le rendu des cadrans et le coût mémoire. Les réglages proposés restent explicites et réversibles.

## Recette et organisation

**Plan parallèle si les outils le permettent** — Un responsable pour le banc, un pour le sol, un pour les routes et le bâti, un pour la forêt, un pour les nuages, un pour le cockpit et un pour la simulation. Un responsable d'intégration garde la main sur les fichiers partagés, les interfaces et le verrou Cargo. Un seul build lourd à la fois avec `-j 2`. Aucun changement de dépendance sans expliquer le besoin, le coût de compilation, les plateformes et la licence. Aucun dépôt de binaires propriétaires.

**Scènes à conserver** — LFAS au parking puis en remorquage, Corbas en finale, caméra forestière fixe, caméra glissante, vol bas diagonal sur cases IGN, vallée et crête, quatre spirales et une inversion, planeur croisant derrière le câble, sortie de nuage lumineuse, retour de tête à 180°, translation d'origine forcée puis naturelle, deux fois le même circuit. Inclure été, hiver et cache vide. Identifier les cas non disponibles sur la machine de test.

**Règle d'acceptation proposée** — Enregistrer CPU et GPU, pilote, alimentation, résolution et qualité réelles, SHA, données locales, scénario, froid ou chaud, répétitions et bruit A/A. Deux chauffes exclues puis cinq cycles ABBA pour la décision, soit dix paires. Publier chaque paire, les p50/p95/p99 en ms, 1 % bas, maximum, temps des passes GPU, RAM, pics graphiques, transferts et coût de démarrage. Comparer les temps d'image et les distributions des écarts appariés. Calculer un intervalle de confiance si l'échantillon le permet. Pour revendiquer une accélération, rechercher huit paires favorables sur dix et un gain robuste supérieur à la variation A/A. Pour une économie de mémoire, annoncer séparément la variation de fluidité.

Une disparition de câble, de piste ou d'un planeur, une trame de forêt absente, une dérive de simulation ou une régression visible des instruments invalide l'activation par défaut. Si un gain est limité à une machine, publier le domaine validé. Si la qualité dépend d'une préférence artistique, présenter les deux séquences en aveugle.

**À rendre après chaque lot** — SHA, fichiers modifiés, commande de test, scène, résultat avec unité, statut parmi `idée`, `calcul`, `test CPU`, `rendu logiciel`, `GPU physique`, `retenu` ou `écarté`, limite observée et moyen de retour arrière. Distinguer les expériences du catalogue des modifications réellement livrées. Poursuivre les lots indépendants si une preuve est momentanément impossible.

## Lectures ciblées

Ces références fournissent des techniques à expérimenter. Les résultats d'autres moteurs ne prédisent pas ceux de Flight Glider.

- [Geometry Clipmaps, GPU Gems 2](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-2-terrain-rendering-using-gpu-based-geometry) et [Large Scale Terrain Rendering, SIGGRAPH 2023](https://advances.realtimerendering.com/s2023/Etienne%28ATVI%29-Large%20Scale%20Terrain%20Rendering%20with%20notes%20%28Advances%202023%29.pdf) pour les mises à jour incrémentales et le terrain.
- [Real-time Realistic Rendering and Lighting of Forests](https://doi.org/10.1111/j.1467-8659.2012.03016.x) et [exemple d'instancing personnalisé de Bevy](https://bevy.org/examples/shaders/custom-shader-instancing/) pour la représentation selon la distance et les lots.
- [Nubis³, SIGGRAPH 2023](https://advances.realtimerendering.com/s2023/Nubis%20Cubed%20%28Advances%202023%29.pdf) et [Spatiotemporal Blue Noise Masks](https://research.nvidia.com/publication/2022-07_spatiotemporal-blue-noise-masks) pour les expériences de ciel et de stabilité temporelle.
- [Guide temporel FidelityFX](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-temporal/), [guide XeSS-SR](https://github.com/intel/xess/blob/main/doc/xess_sr_developer_guide_english.md) et [intégration DLSS de Bevy](https://github.com/bevyengine/dlss_wgpu) pour les entrées de reconstruction. Vérifier les versions réellement verrouillées par le projet.
- [Informations de mémoire DXGI](https://learn.microsoft.com/fr-fr/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info) et [Radeon GPU Profiler](https://gpuopen.com/rgp/) pour la distinction entre budget, occupation et coût d'une passe.
