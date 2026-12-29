# Flight Glider • Plus de paysage par milliseconde

## Reprise sur la branche de travail (29/12/2026)

| Proposition | Sort |
|---|---|
| Herbe à gabarit partagé (`1ad9fea`) | **Reprise, active par défaut** (`FG_HERBE_BLOCS=0` pour l'ancien), par-dessus les cultures debout. Image inchangée (écart moyen 0,7 sur 255 avec le vent) |
| Normales des arbres lointains lues après le test de couverture (`a1770fa`) | **Reprise**, adaptée à l'atlas fabriqué par le jeu |
| Banc A/B (`722f062`, `7f2a3b2`) | **Repris** ; à lancer sur un PC avec carte graphique |
| Audit de transparence de l'atlas | **Retiré** : l'atlas PNG n'existe plus, les arbres sont fabriqués par le code (24 cases, autre format). Ses chiffres ci-dessous ne valent que pour l'ancien atlas |
| Arbres lointains en 16 octets, distances du ciel en 16 bits, définition interne réduite | **Non faits** |

Pour savoir où part la mémoire : `FG_MEMOIRE=1` (inventaire des allocations, textures et maillages) et `FG_CHRONO=1` (mémoire à chaque étape du chargement).

---

**Mandat pour Claude** — Priorité au cockpit lisible, au terrain identifiable et à la fluidité sur mémoire partagée, puis aux cartes de 2 à 4 Gio et aux RTX. Préserver la cadence de la simulation, les commandes, le vol et la météo physique. Les optimisations restent dans `fg-rendu` et les outils. Travaille sur une branche d'essai. Mesure, implémente, compare et garde les gagnants. Un seul build lourd à la fois, `-j 2`.

Base inspectée à `96e49284` sur `claude/clever-babbage-gqhl73`. Refaire l'inventaire sur ton HEAD, surtout si la génération procédurale d'arbres est en cours. Branche de propositions `perf/propositions-gpu-modestes`. Les deux essais graphiques sont indépendants et à évaluer séparément. Aucun résultat FPS ou VRAM matérielle ici.

## 1. Par où commencer

| Question | Essai | Décision proposée |
|---|---|---|
| Qui coûte le plus, pixels, sommets ou CPU ? | Même scène à 100 %, 80 %, 67 % de définition linéaire. Désactiver une seule passe à la fois dans les essais de diagnostic. Comparer temps GPU et temps d'image | Forte pente avec les pixels → ombres, sol, végétation et ciel. Pente faible → tester géométrie, synchronisations, extraction et streaming |
| Où disparaît la mémoire ? | Compter les ressources à la création et à la libération. Vérifier sur une capture GPU | Réduire d'abord les cinq catégories qui dominent le pic, y compris le pic du changement de secteur |
| Peut-on conserver le même nombre de brins ? | `1ad9fea0`, variable `FG_HERBE_BLOCS=1` | 27,50 Mio de géométrie brute en moins à densité 30. Vérifier le surcoût d'instances et du shader |
| Combien de normales ne contribuent jamais ? | `a1770fac`, deux binaires | Comparer les compteurs de textures et le p95, contrôler le feuillage en mouvement et à contre-jour |
| Quelle API sur ce PC ? | `--test api` sur un même exécutable sans DLSS | Comparer Vulkan et DX12 par GPU et pilote. En cas d'égalité conserver le choix existant |

Objectifs d'ingénierie à tester, sans les présenter comme des performances acquises.

- **iGPU** avec RAM partagée, 720p puis 900p, p95 visé ≤ 33,3 ms. Mesurer aussi la bande passante et les pointes de RAM.
- **2–4 Gio** en 1080p, viser p95 ≤ 16,7 ms, p99 ≤ 25 ms et aucune éviction répétée. Essayer un plafond initial de travail de 70 % du budget disponible rapporté, ajusté après mesure. Le budget fluctue avec les autres applications.
- **Ambition** sur une scène aujourd'hui lente, diviser le p95 par deux à sortie visuelle comparable. Abaisser de 30 % le pic de mémoire graphique sur le parcours chargé. Exiger un facteur 10 uniquement sur une ressource ou une passe nommée.
- Une passe de 4 ms dans une image de 20 ms, accélérée dix fois, donne au mieux 16,4 ms si elle est entièrement sur le chemin critique. Soit 50 → 61 i/s environ. Publier les deux échelles.

## 2. Prendre seulement les briques utiles

Après `git fetch origin perf/propositions-gpu-modestes`, utiliser des commits séparés sur ton propre chantier. Ne pas fusionner toute la branche par réflexe.

| Commits dans l'ordre | Contenu | Comportement |
|---|---|---|
| `722f062a` puis `7f2a3b2a` | Banc A/B et audit PNG | Outils seuls, utilisables pour API et forêt sans le prototype d'herbe |
| `1ad9fea0` | Grille partagée et tests Rust | Grille originale si variable absente ou égale à 0. Le shader commun comporte aussi la nouvelle branche, donc contrôler le coût face au parent |
| `a1770fac` | Lectures différées des normales, un fichier WESL | Actif dès inclusion de ce commit. Son parent `7f2a3b2a` est le témoin direct |

Exemple de validation locale sur Windows, depuis la racine, sur le parent du shader puis son commit. Garder le même SDK, le même verrou Cargo et le même pilote. Le dossier de sortie de chaque test doit être neuf. La photo fine IGN de Corbas et le terrain local sont requis. Comparer les deux binaires depuis la même racine avec les mêmes assets.

```powershell
git fetch origin perf/propositions-gpu-modestes
git worktree add --detach ../fg-banc-foret 7f2a3b2a
cd ../fg-banc-foret
python -B tools/test_bench_herbe_ab.py -v
python tools/audit_alpha_foret.py
cargo test --locked -j 2 -p fg-rendu
cargo build --release --locked -j 2 -p fg-rendu
Copy-Item target/release/fg-rendu.exe target/release/temoin.exe
git switch --detach a1770fac
cargo test --locked -j 2 -p fg-rendu
cargo build --release --locked -j 2 -p fg-rendu
```

Les données locales ignorées par Git restent dans le répertoire de jeu initial. Pour les conserver, lancer depuis cette racine `python ../fg-banc-foret/tools/bench_herbe_ab.py` et pointer `--exe` et `--exe-b` vers les deux exécutables dans `../fg-banc-foret/target/release/`. Les commandes suivantes supposent que le banc et les données sont réunis à la racine du worktree.

```powershell
python tools/bench_herbe_ab.py --test api --exe target/release/temoin.exe --sortie target/ab-api
python tools/bench_herbe_ab.py --test herbe --exe target/release/temoin.exe --backend vulkan --sortie target/ab-herbe
python tools/bench_herbe_ab.py --test foret --exe target/release/temoin.exe --exe-b target/release/fg-rendu.exe --rayon 1800 --sortie target/ab-foret3
python tools/bench_herbe_ab.py --test foret --exe target/release/temoin.exe --exe-b target/release/fg-rendu.exe --rayon 1000 --sortie target/ab-foret1
```

- Ajouter `--profil` pour une série diagnostique distincte si les horodatages fonctionnent. Tester aussi `--backend dx12` sous Windows. Vérifier la résolution réelle et la présentation dans une capture. Le JSON de `scene.rs` reprend la résolution demandée. Désactiver le limiteur et l'adaptation dynamique pour comparer.
- Deux chauffes exclues puis trois cycles ABBA, donc six paires de 12 s par défaut. Les JSON et journaux restent sur disque. Un gain positif favorise B. Étendre à cinq cycles pour décider. Exiger au moins huit paires favorables sur dix et un écart supérieur à la dispersion A/A. Vérifier aussi les p99. Les lectures de pilotes et noms d'adaptateurs peuvent diverger selon l'API. En cas de doute vérifier matériellement la carte choisie.
- Le marqueur d'herbe indique le passage dans la branche visible du CPU. Une capture doit confirmer l'herbe, les appels de dessin et l'absence d'erreur WESL. Pour la forêt, contrôler que la caméra montre une zone dense. Choisir au besoin `--cam-fixe x y agl az el`. Les rayons 1 000 et 1 800 testent respectivement une et trois vues au maximum sur la base inspectée.
- Le mode banc en vol suit une trajectoire au cours du temps. Pour une comparaison stricte, ajouter un replay daté par tick avec météo, vent, phase des nuages, exposition, trafic, caméra et jitter figés aux mêmes instants. Repartir d'un cache froid pour une série séparée. Ne jamais mélanger passage froid et régime établi.

## 3. Deux expériences prêtes à réfuter

### Herbe partagée

Dans `herbe_gpu.rs` les trois anneaux sont déjà toriques et le placement se fait sur le GPU. À densité 30, les côtés 363, 305 et 281 donnent **303 755 candidats**. Chaque candidat occupe 5 × 12 + 9 × 4 = 96 octets de données géométriques. La version B réutilise le même maillage par blocs avec indices u16. Chaque `MeshTag` fournit le premier rang dans l'anneau. Le shader reconstitue les indices de colonne et de ligne avant le repli torique, le hachage, la photo, les exclusions de piste et le vent.

| Densité | Candidats | Entités B | Surplus de places à écarter | Rapport des octets de maillage A/B |
|---:|---:|---:|---:|---:|
| 1 | 49 214 | 14 | 16,52 % | 14,79× |
| 10 | 101 998 | 26 | 4,41 % | 30,65× |
| 30 | 303 755 | 76 | 2,48 % | 91,27× |
| 60 | 605 514 | 149 | 0,79 % | 181,95× |

À 30, **29 160 480 → 319 488 octets** de sommets et indices. Le bilan exclut les entités, alignements, commandes et buffers internes. Le nombre de brins utiles et de triangles par brin est inchangé. Les lectures et les invocations ne diminuent pas dans ce rapport. Vérifier en particulier la division entière, le modulo, la récupération de tag et le nombre réel de lots Bevy. Le chiffre de `assets_meshes_mib` dans `bench.rs` omet les maillages conservés uniquement côté rendu.

Si le débit baisse, tester des bandes de rangées propres à chaque largeur avec un décalage de ligne, puis des blocs 2D et un test de bord. Si les sommets dominent toujours, comparer un calcul par brin avec compactage GPU des survivants et dessin indirect à un découpage par bouquets. Réutiliser les données en espace monde. Tester les réapparitions, la translation d'origine et les virages à 180°. Repli sans compute pour les petites cartes.

### Forêt et pixels transparents

Le PNG de base `assets/textures/foret/imposteurs_couleur.png` fait 4 096 × 2 048, soit 512 vues de 128². Mesure reproductible par `tools/audit_alpha_foret.py` avec Pillow. **6 463 161 / 8 388 608 texels** ont un alpha inférieur à 0,42. Les groupes alignés entièrement sous ce seuil représentent 75,62 % des 2 × 2, 70,76 % des 8 × 4 et 68,82 % des 8 × 8. Refaire la mesure sur les imposteurs produits par le futur générateur Rust.

Le shader original lit couleur et normale de chaque vue retenue avant le rejet par alpha combiné. La variante conserve les gradients explicites, ignore une projection hors cadre, combine les alphas puis lit les normales des seules contributions positives après le rejet. Les texels PNG ne prédisent ni le taux de rejet écran ni la durée GPU. BC3, filtrage, pondération de trois vues, exécution par groupes, registres et ordonnancement du compilateur influent sur le résultat. Vérifier les instructions et la pression de registres si le gain est nul.

Deuxième piste visuelle, `foret_textures.rs` stabilise la couverture au seuil 0,5 et le shader coupe à 0,42. Mesurer la silhouette de chaque essence par mip après filtrage BC3 avant de toucher aux seuils. Les 19 056 texels du PNG entre les deux ne suffisent pas à prouver un défaut.

## 4. Chantiers à répartir

Un responsable de l'intégration tient le replay et le tableau des coûts. Chaque chantier commence par une mesure du problème et produit un changement réversible. Éviter les éditions concurrentes de `main.rs`, `scene.rs` et `gfx.rs`. Les expériences sans GPU livrent calculs et tests avec le statut matériel restant à établir.

### A • Exploiter la spirale, le vol de pente et la finale

1. Prédire à 1, 3 et 8 secondes une enveloppe de positions et de regards avec vitesse, taux de lacet et direction de caméra. En spirale stable, mesurer la période et garder les tuiles de la couronne récemment observée pendant un tour si le budget le permet. Après inversion du virage ou changement de vue, casser la prédiction. En transition, précharger un corridor étroit. Près du sol, donner la priorité aux marquages, obstacles, lisières et textures de piste.
2. Distinguer les pages visibles, revisitées probablement, préchargées et spéculatives. Garder les parents à basse résolution. Limiter la file et annuler les travaux devenus inutiles avant décodage. À budget mémoire égal, comparer à LRU sur deux tours, un demi-tour brutal et un survol rectiligne. Publier les octets relus par tour, le taux de pages manquantes visibles et le p99. Une prédiction qui dégrade la transition reste expérimentale.
3. Partager la topographie entre visibilité et streaming. Construire une pyramide min/max du relief. Sur le CPU, tester une borne conservative d'horizon pour écarter les cellules complètement cachées derrière une crête, hauteur maximale des objets comprise. Garder tout cas douteux et les planeurs. Sur GPU, confronter au Hi-Z lorsque la profondeur existe déjà. Ne pas imposer une prépasse à un iGPU pour un ciel ouvert. Réinitialiser après téléportation et changement d'origine.

### B • Obtenir plus de forêt et de bâti sans explosion du nombre d'entités

- `foret_view.rs::maillage_imposteurs` duplique 4 × (12 + 16 + 4) + 6 × 4 = **152 octets par arbre**. Prototyper un quad partagé avec **32 octets par instance** contenant pied xyz, hauteur, largeur, cap, essence et teinte. Le numéro du coin vient du quad. À 100 000 arbres cela représente 15,2 → 3,2 Mo avant métadonnées. Conserver le culling par cellule et les mêmes bornes de vent. Comparer vertex buffer par instance et lecture de stockage selon les limites wgpu. Éviter une entité Bevy par arbre lointain.
- Variante 16 octets à part. Six u16 pour les coordonnées locales xyz, hauteur, largeur et cap, puis trois u8 de teinte et un d'essence. Origine et échelles dans l'en-tête de cellule. Calculer les bornes réelles avec débord et enfoncement, repli 32 octets si nécessaire. Exiger une erreur projetée inférieure à 0,25 pixel au premier LOD qui l'utilise. Les variantes compactées sont avec perte.
- Préparer en Rust une bibliothèque déterministe de troncs, couronnes, branches, cartes de feuilles et vues. Clé de cache = version du générateur, graine, espèce, saison, réglages, format GPU. Générer une seule fois les variantes, écrire atomiquement, charger les blocs compressés et mips directement si compatibles. Mesurer premier démarrage, démarrage suivant et pics temporaires. Répartir le travail hors thread de rendu. Garder le même arbre aux changements de LOD, y compris sa teinte et le vent.
- Pour les massifs lointains, tester une surface de canopée continue issue des hauteurs existantes avec normales filtrées et ombre moyenne. Garder les arbres individuels sur les lisières et la ligne de crête, préserver les clairières. Pour le bâti, mesurer le regroupement par îlot, les prototypes de toits et façades instanciés, puis la cuisson des détails fixes dans une texture de quartier. Garder les silhouettes, balises, fils et véhicules distincts.
- Évaluer maillages par grappes et dessin indirect multi-objets sur les géométries denses à nombreuses occultations. Les quads déjà simples ne justifient pas à eux seuls des mesh shaders. Chiffrer aussi le coût de construction et la mémoire du nouvel index.

### C • Rendre les transferts prévisibles

- Les orthophotos utilisent déjà BC1 et `couches.rs` fait des écritures partielles. Un seul tableau 2 048² de huit couches avec mips pèse **21,33 Mio** en BC1. Le nombre maximal de tableaux ne donne pas leur occupation. Compter couches occupées, libres, fragmentation, octets en attente, double résidence CPU/GPU et nombre de copies par image. Essayer une taille de pool pilotée par les octets et la demande.
- Borner les envois par temps et octets. Commencer les essais à 1, 2 et 4 Mio par image et 0,3–0,8 ms de préparation CPU, puis mesurer. Les grandes couches dépassent certains plafonds. Autoriser au moins un transfert qui progresse, ou fragmenter en bandes alignées sur les blocs. Numéro de génération par emplacement, abandon des écritures obsolètes, signal de disponibilité et parent valide avant toute publication. Tester un demi-tour pendant le chargement et la réutilisation de la même couche.
- Tester un cache de pages virtuelles 128² ou 256² avec bordure, retour CPU différé et table d'indirection uniquement si les mesures montrent beaucoup de texels résidents inutilisés. Vérifier l'anisotropie rasante et les coutures. Pour l'altitude, anneaux de grilles à topologie fixe, mise à jour des seules bandes découvertes et raccord progressif sans fissure. La physique conserve sa propre précision.
- Audit de formats par matériau. BC1 pour opaque compatible, BC3 déjà présent sur la végétation, BC5 pour les normales à deux canaux, BC4 pour un masque isolé, BC7 à comparer sur les détails couleur sensibles. Conserver le bon espace de couleur, les canaux indépendants et le repli sans BC. Les cartes qui ont la même fréquence et les mêmes UV peuvent partager des canaux. Ne pas confondre la taille du PNG ou KTX2 avec celle de l'image GPU transcodée.

### D • Ciel, sol et ombres à faible coût

- `ciel_vol.rs` utilise trois panoramas, couleur RGBA16F et distance R32F. Les six surfaces seules représentent **18 / 40,5 / 72 Mio** en léger / moyen / élevé ou ultra. À 64 bandes et une bande par image, un tour dure 2,13 s à 30 i/s. Essayer une mise à jour prioritaire des directions visibles, avec priorité croissante pour les zones anciennes. Pour que l'ordre change la fraîcheur à l'écran, publier par tuile cohérente avec sa position de référence, halo et transition. Réordonner les bandes en attendant toujours le panorama complet ne suffit pas.
- Comparer une distance normalisée sur 16 bits avec code réservé pour le ciel, ou une répartition logarithmique si la précision proche l'exige. À 2 048 × 1 024, les distances passeraient de 24 à 12 Mio si le format à deux octets est réellement accessible en stockage sur le matériel. La portée est de 80 km, attention au dépassement du flottant 16 bits en mètres. Contrôler occultations des sommets, entrée dans les nuages et changement brutal de visibilité. Conserver R32F en repli.
- Sol en coordonnées monde. Mettre en cache sur des pages les composantes lentes du matériau telles que teinte, rugosité et normale moyenne. Réévaluer par pixel la partie dépendant de la vue et des lumières. Couper le relief de détail quand son déplacement projeté devient subpixel. Utiliser le gradient d'écran pour l'anisotropie. Faire un passage rasant au soleil bas avant de valider.
- Ombres directionnelles stabilisées sur la grille des texels. Séparer les objets fixes et les mobiles si la mémoire le permet. Invalider les régions modifiées par soleil, vent important, changement de LOD ou arrivée d'une cellule. En vol haut, comparer avec un masque de visibilité solaire du relief. Éviter les mises à jour de cascades quand elles n'apportent aucun détail perceptible.

### E • Garder l'image du pilote nette

Construire une interface de reconstruction du monde avec couleur HDR, profondeur, mouvement, exposition, jitter, historique valide et, selon la technique, masque réactif. Comparer d'abord le natif à une résolution interne de 85 % puis 75 % par axe. À 75 %, le monde comporte **43,75 % de pixels en moins** avant coût de reconstruction. Mesurer ce coût et les buffers supplémentaires.

- Préserver HUD, cartographie, aiguilles, petits planeurs, câble de remorquage, fil de laine et balises. Tester le rendu du cockpit à la sortie native avec profondeur et occultations cohérentes, prise en compte de la verrière, réflexions et exposition. Comparer une passe dédiée aux seules surfaces d'instruments avec un second rendu complet du cockpit.
- Vérifier les mouvements de la caméra, des ailes et de la végétation. Les matériaux personnalisés d'herbe et d'imposteurs désactivent leur prépasse actuelle. Corriger les vecteurs manquants ou isoler les zones concernées. Couper l'historique au changement de vue, téléportation et recentrage. Surveiller les traînées sur les aiguilles, le câble et les arbres qui se détachent du ciel.
- Conserver une voie légère SMAA et netteté réglable. Comparer reconstruction spatiale et temporelle compatible sur les GPU visés. Évaluer XeSS-SR et FSR seulement si les formats, API et licences conviennent. Tester DLSS Super Resolution en option Bevy/Vulkan sur RTX, sans SDK ou DLL propriétaire ajouté au dépôt. Vérifier le repli au démarrage. Un essai de génération d'images vient ensuite avec latence et FPS rendus séparés.
- Tester l'ombrage à taux variable si le backend l'expose, d'abord sur les zones lisses du ciel et les surfaces très lointaines. Une piste en finale ou un autre planeur en périphérie doit rester identifiable. En l'absence de support, tester des passes ciblées à définition réduite. Ne pas refondre le moteur pour une fonctionnalité isolée.

## 5. Critères de livraison

Préparer des extraits synchronisés au sol dans l'herbe, en remorquage, en virage à 45° sur forêt, en spirale complète répétée, en passage de crête, sous les cumulus à contre-jour et en courte finale. Ajouter un retour de caméra à 180°, une translation d'origine et le retour au menu après 30 minutes.

1. Sur chaque matériel disponible, publier SHA, options, pilote, API réellement obtenue, résolution interne et de sortie, limiteur, réglage d'alimentation, p50/p95/p99 en ms, 1 % bas, temps GPU par passe, CPU extraction/préparation, octets transférés, RAM et mémoire graphique maximale avec méthode. Signaler les compteurs absents. Distinguer mémoire partagée et dédiée.
2. Comparer les mêmes images et séquences, y compris crops des instruments, câble, marquages, cimes et horizon. Pour les transformations supposées exactes, fournir un diff avec animation et jitter synchronisés. Pour les approximations, comparaison à l'aveugle et mesure temporelle du scintillement. Rejeter les trous, silhouettes perdues et retards de commande même si la moyenne progresse.
3. Traquer les à-coups avec les pires images annotées, files de décodage, compilation de pipelines, allocations et transferts. Préchauffer les variantes fréquentes, différer les autres. Vérifier que les buffers cessent de croître sur un second circuit.
4. Livrer un tableau par essai avec preuve, coût, effet visuel, régression éventuelle, verdict et retour arrière. Les pistes non testées restent ouvertes. Un résultat sur GPU dédié ne qualifie pas un iGPU. Aucune activation générale par défaut sur la seule base d'une formule.

## Références techniques

- [Sélection des backends wgpu 30.0.2](https://docs.rs/wgpu/30.0.2/wgpu/struct.Backends.html) et [exemple d'anticrénelage Bevy 0.20.1](https://docs.rs/crate/bevy/0.20.1/source/examples/3d/anti_aliasing.rs)
- [Intégration Vulkan de DLSS dans wgpu](https://github.com/bevyengine/dlss_wgpu), [guide FSR temporel](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-temporal/) et [guide XeSS-SR](https://github.com/intel/xess/blob/main/doc/xess_sr_developer_guide_english.md)
- [Grilles emboîtées pour le terrain](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-2-terrain-rendering-using-gpu-based-geometry) et [ombrage à taux variable sous D3D12](https://learn.microsoft.com/en-us/windows/win32/direct3d12/vrs)
