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
| 71 | Revenir 10 s en arrière (Retour arrière), solo | test CPU | rejouer les mêmes commandes redonne position et vitesse identiques | testé sur le scénario de démonstration ; notation et trace ne reculent pas | `retour_view.rs` |
| hors | Routes en tracé BD TOPO avec marquage calculé | rendu logiciel | captures rue, village, vue haute | règles de marquage non vérifiées | dossier `routes-secteur` absent = pas de routes |
| hors | Moellons sur les maisons anciennes | rendu logiciel | captures rue et village | proportion (2 sur 3) choisie à l'œil | `toits_tuiles.wesl`, variable `rustique` |
| hors | Pilote lisible, conseil de train réservé aux trains rentrants | rendu logiciel | captures du poste | | |

## En cours

01 (preuve de forêt dans le banc), 11 et 12 (sol : mipmaps et fenêtre incrémentale), 31 et 32 (graine stable des arbres,
normales à définition réduite), 41 (distances compactes des nuages).

## Écarté

| Sujet | Raison |
|---|---|
| Carte de distance aux routes à 3 m par point sur tout le secteur | 0,38 % des pixels changés à 220 m et flou au niveau de la rue ; remplacée par les routes en tracé |

## Pas commencé

Le reste du catalogue.
