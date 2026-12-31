# Journal de la campagne VOL-GPU-2

Suivi des expériences de `VOL-GPU-2.md` et des ajouts hors catalogue. Statuts : `calcul`, `test CPU`, `rendu logiciel`,
`GPU physique`, `retenu`, `écarté`. **Aucune mesure sur carte graphique physique n'a été faite** : la machine de
développement n'en a pas.

## Réalisé

| N° | Sujet | Statut | Preuve | Limite | Retour arrière |
|---|---|---|---|---|---|
| outils | Laboratoire Python et contrat de preuve de forêt (commits repris) | test CPU | 14 tests, graines 301226 et 7321 | modèles, pas le moteur | retirer les deux commits |
| 21, 22 | Routes : au plus 121 cases sondées au lieu de tout le secteur | test CPU | mêmes cases que le balayage complet, y compris coordonnées négatives | gain CPU non chronométré ; sur un petit secteur, plus de sondes que de cases | `routes_view.rs::a_construire` |
| 23 | Routes : plus de construction de tout le rayon au premier chargement | test CPU | le proche (900 m) part d'un coup, puis 3 cases par image | pic non chronométré | constantes `PROCHE_M`, `PAR_IMAGE` |
| 11 | Sol : plus de chaîne de mipmaps calculée puis jetée | rendu logiciel | textures finales identiques octet pour octet (test), captures | 5,6 Mo d'intermédiaires en moins par calcul (déduit), non chronométré | commit seul |
| 12, 13 | Sol : fenêtre circulaire, seules les pages de 128 m entrantes sont composées et écrites | rendu logiciel | fenêtre torique égale à la composition entière (test) ; captures avec et sans après des pas vers l'ouest et en diagonale : pas de couture | pas sur un axe 7 à 8 fois moins long sur CPU (profil de test) ; 0,87 Mo écrits au lieu de 6,99 Mo (calculé) | `--sans-tore` |
| 41 | Nuages : distances des panoramas sur 2 octets | rendu logiciel | codec vérifié sur tous les codes (erreur d'au plus 1 m) ; temps figé, 0,04 à 0,2 % de pixels différents | 3 à 12 Mo de mémoire vidéo en moins (calculé) | `FG_CIEL_R32F=1` |
| 44 | Nuages : plancher, plafond et voiles par case | rendu logiciel | sortie identique au bit près dans la marche portée en Rust ; capture d'un ciel d'orage sans coupure | lectures filtrées −41 à −79 % (comptage CPU, réglage léger) ; +6 à +13 ms de préparation, hors fil principal | commit seul |
| 01 | Banc : la forêt doit être dessinée avant et pendant la mesure | rendu logiciel | banc réel : 30 262 arbres soumis à chacune des 1 041 images, rapport accepté par `tools/preuve_foret.py` | caméra fixe et vue extérieure seulement ; imposteurs seuls comptés | commit seul |
| 31 | Arbres : graine tirée de la case, stable au recentrage | test CPU | tests | | commit seul |
| 32 | Arbres lointains : normales à demi-définition | rendu logiciel | 24 Mo de mémoire vidéo en moins (calculé) ; vues aériennes au soleil bas indiscernables | éclairement au loin différent de −16 à +24 % au dernier niveau (estimation CPU) | `--normales-arbres-pleines` |
| hors | Nuages : carte du panorama suivant dessinée sur une tâche de fond | rendu logiciel | captures | supprime un à-coup de 23 à 90 ms (mesuré en profil de développement, avant) | commit seul |
| hors | Arbres plantés d'après CoSIA hors des bois de la BD TOPO | rendu logiciel | captures avant et après | environ 0,4 Mo de mémoire par tuile lue ; hauteurs choisies à l'œil ; les petites couronnes (au plus 30 cases de 2 m) sont plantées une à une à leur place | commit seul |
| outil | `--temps-fige` pour comparer deux rendus | | | | |
| outil | `tools/mesure_gpu.py` : chaque optimisation contre son témoin sur carte graphique physique | test CPU | 3 tests | jamais lancé sur une carte physique | |
| 71 | Revenir 10 s en arrière (Retour arrière), solo | test CPU | rejouer les mêmes commandes redonne position et vitesse identiques | testé sur le scénario de démonstration ; notation et trace ne reculent pas | `retour_view.rs` |
| hors | Routes en tracé BD TOPO avec marquage calculé | rendu logiciel | captures rue, village, vue haute | règles de marquage non vérifiées | dossier `routes-secteur` absent = pas de routes |
| hors | Moellons sur les maisons anciennes | rendu logiciel | captures rue et village | proportion (2 sur 3) choisie à l'œil | `toits_tuiles.wesl`, variable `rustique` |
| hors | Pilote lisible, conseil de train réservé aux trains rentrants | rendu logiciel | captures du poste | | |
| hors | Compression BC1 du sol : couleur choisie par projection, blocs copiés par lignes | test CPU | erreur quadratique 5,492 contre 5,493 sur une image d'essai de 2048² ; 34 → 25 ms (rustc -O, hors du moteur) | non chronométré dans le jeu | commit seul |
| outil | `tools/hors_carte` : statistiques du pilote AMD (RADV) pour une puce donnée, sans la carte | calcul | 164 étages compilés pour navi23 (RX 6600), rattachés à leur pipeline et à leur effet | statique : une boucle comptée une fois, ni mémoire ni filtrage ; pas des images par seconde | |
| hors | Sol : éclairage complet compilé seulement avec `--sol-pbr` ; roche et neige lues seulement où elles servent | `cout_shaders.py`, navi23 | pixels du sol : 14 583 → 10 283 instructions, 375 → 195 lectures mémoire, 128 → 96 VGPR | statique ; non chronométré sur une carte | commit seul |
| outil | Comptage des pixels par passe (`--profil --bench`, rendu logiciel, village LFAS en 1280×720) | statistiques de pipeline | passe opaque 555 000 pixels, ciel 922 000, prépasse 491 000, TAA et netteté 922 000 ; 1,17 million de sommets en passe opaque | ne pas figer le temps (`--temps-fige` bloque le banc) | |
| hors | Ombres adoucies (PCSS) retirées du moteur ; ombres de contact réservées au préréglage ultra (réglable) | `cout_shaders.py`, navi23 ; captures | façades : 7 417 → 5 941 instructions et 189 → 123 lectures mémoire ; forêt lointaine 4 637 → 3 211 ; 0,11 % des pixels changés au village | statique ; non chronométré sur une carte ; images comparées en rendu logiciel | `ombres-contact=oui` dans les graphismes |

## Écarté

| Sujet | Raison |
|---|---|
| Carte de distance aux routes à 3 m par point sur tout le secteur | 0,38 % des pixels changés à 220 m et flou au niveau de la rue ; remplacée par les routes en tracé |
| Fenêtre de sol : niveaux de 4, 2 et 1 texels | jamais lus (il faudrait 256 m par pixel) |
| Effacer les ombres de la photo en lisant sa clarté à 16 m | à l'écran, les taches restaient : c'étaient les couronnes d'un verger, pas des ombres |
| Distances des nuages en `r16uint` | non garanti par wgpu, aucun gain sur deux codes par mot de 32 bits |
| Arbres : couleur à demi-définition | toucherait la silhouette |
| Répartiteur commun (budget de temps par image et priorité au terrain) | mesuré au banc : intégrer coûte au plus 4,3 ms par image (1,7 ms sans lui) et le terrain est prêt à 2,8 s près ; rien à gagner |

## Herbe

- Herbe refaite (touffes, normale de brin, épaississement vu par la tranche, fondu lointain, fleurs par mois) et tri des
  brins hors du cadre avant les lectures de textures. Mesure statique sur AMD RX 6600 simulé, shader de sommets de
  l'herbe : 2025 → 2530 instructions, 22 lectures mémoire inchangées, 40 → 48 registres ; pixels : 710 → 772. En
  contrepartie, le demi-angle des brins traités passe d'environ 101° à 49° autour du regard (calcul, non mesuré sur
  carte), soit à peu près deux fois moins de brins menés au bout du shader. Le nombre de brins posés ne change presque pas
  (303 000 → 306 000 au réglage de référence).

## Bevy (copie corrigée dans `vendor/bevy_pbr`)

- Fuite de la répartition des lampes (PR Bevy n° 26588) : **mesurée dans le jeu** avec une sonde temporaire, la liste
  « en attente » gagnait une entrée de 40 octets par image et par vue (150 après 150 images), soit environ 9 Mo par
  heure de vol à 60 images/s et par vue (calcul). Corrigée.
- Répartition des lampes à vide : en vol (ni lampe, ni sonde, ni décalque), Bevy recréait et réécrivait à chaque image
  environ 0,5 Mo de tampons par vue (calculé d'après les capacités par défaut) puis lançait cinq passes. Désormais des
  tampons vides sont posés une fois (journal `bevy_pbr::cluster=debug` : une ligne par vue). Le hangar, qui a une lampe,
  garde le chemin complet (capture identique à 0,03 % de pixels près). Gain de temps non chronométré.
- Anticrénelage des reflets (matériaux standard) : deux dérivées et quelques multiplications par pixel. Captures
  cockpit et extérieur : 0,09 % et 0,02 % de pixels changés, sur les arêtes et pièces fines. L'effet attendu (moins de
  scintillement) se voit en mouvement : **non vérifié**.

## Pas commencé

Le reste du catalogue.
