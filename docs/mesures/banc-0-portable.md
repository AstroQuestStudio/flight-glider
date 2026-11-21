# Banc n°0 — performances du client sur le portable de Mathis (21/11/2026)

**Ce que c'est** : une première mesure de la fluidité du client `fg-rendu` sur la machine la plus modeste du projet.
**Ce que ce n'est pas** : une comparaison avec Condor (non mesuré ici), ni une preuve que le rendu final tiendra : la scène est encore très simple (voir « Limites »).

## Machine
- Intel Core i7-1165G7 (4 cœurs), **carte graphique intégrée Intel Iris Xe** (pilote 101.7026), **Vulkan**, 15,7 Go de RAM, Windows 11 (26200).
- Roblox et les autres gros programmes fermés pendant la mesure.

## Méthode (reproductible)
```
cargo build -j 1 -p fg-rendu
target/debug/fg-rendu.exe --bench 30 --res 1280x720 --warp 20
target/debug/fg-rendu.exe --bench 30 --res 1920x1080 --warp 20
```
- Profil de compilation `dev` du dépôt : nos crates en `opt-level 1`, les dépendances (Bevy…) en `opt-level 3`. **Pas** le profil `release` : les chiffres réels du produit seront meilleurs.
- Synchronisation verticale **désactivée** (`AutoNoVsync`) pour mesurer la machine et non l'écran.
- Le banc fait voler des virages en S (le terrain défile et se recharge), mesure chaque temps d'image après 3 s d'échauffement pendant 30 s, puis affiche moyenne, p50, p95, p99 et max. Le script de mesure de mémoire lit le pic de mémoire vive (RAM) du processus toutes les 500 ms.

## Résultats
| Résolution | Images mesurées | Moyenne | p50 | p95 | **p99** | max | Pic de RAM |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1280 × 720 | 5 511 | 5,44 ms (**184 i/s**) | 5,39 | 6,42 | **6,97 ms** | 20,97 ms | 869 Mo |
| 1920 × 1080 | 3 704 | 8,10 ms (**123 i/s**) | 8,07 | 9,26 | **9,88 ms** | 17,66 ms | 922 Mo |

Lecture : à 16,6 ms par image (60 i/s) il reste environ 60 % de marge en 1080p sur cette scène. Le p99 reste proche de la moyenne (pas de saccades régulières), le pire cas isolé fait 21 ms en 720p.

## Ce que contient la scène mesurée
- Terrain d'essai procédural en quadtree à niveaux de détail, **228 morceaux** (~4 500 sommets chacun, soit un peu plus d'un million de sommets), couleurs par sommet, jupes anti-fissures.
- Un planeur de substitution (8 formes simples), un soleil **sans ombres**, brouillard de distance, **pas de nuages, pas de textures, pas d'eau, pas de végétation, pas d'atmosphère calculée**.
- Anticrénelage coupé (MSAA désactivé).

## Limites (à lire avant de se réjouir)
1. **La scène est minimale.** Ombres, nuages volumétriques, végétation, textures haute définition et atmosphère coûteront du temps d'image ; il faudra refaire ce banc à chaque ajout et garder un budget par poste (ADR 0002).
2. La VRAM n'est pas mesurée (carte intégrée : elle partage la RAM).
3. Une seule machine, une seule scène, une seule trajectoire. Pas de test de démarrage à froid.
4. Le coût de génération des morceaux de terrain se fait hors du fil de rendu ; le max de 21 ms correspond sans doute à l'intégration d'un maillage (à vérifier).
5. Aucune mesure sur Condor 2 ou 3 : on ne peut donc **rien affirmer** de comparatif.

## Prochaine étape
Ajouter ces mesures à chaque nouvelle fonctionnalité visuelle (ciel, nuages, ombres) et les inscrire ici avec la date et le commit.

## Mise à jour : corps rigide 6 ddl par défaut (21/11/2026)
Même méthode, même scène, avec le corps rigide à la place du point-masse (modèle par défaut du client).

| Résolution | Moyenne | p50 | p95 | **p99** | max | Pic de RAM |
|---|---:|---:|---:|---:|---:|---:|
| 1280 × 720 | 5,44 ms (**184 i/s**) | 5,39 | 6,33 | **6,92 ms** | 18,30 ms | 872 Mo |
| 1920 × 1080 | 8,07 ms (**124 i/s**) | 8,05 | 9,36 | **9,95 ms** | 16,39 ms | 902 Mo |

Coût de simulation par pas de 1/240 s (profil elease, cargo test -p fg-sim --release -- --ignored --nocapture) : **point-masse 2,3 µs, corps rigide 10,4 µs** pour une cible de l'ADR 0004 inférieure à 200 µs. La physique ne pèse donc pas sur la fluidité : le temps d'image est entièrement du rendu.

## Mise à jour : ciel dégradé et cumulus issus des thermiques (21/11/2026)
Ajout d'un dôme de ciel (dégradé, halo solaire, couleur d'horizon = brouillard) et d'un parc de 256 cumulus réutilisés (7 boules chacun, jusqu'à 22 km), alimentés par les thermiques réels de l'atmosphère. Même méthode, même trajectoire.

| Résolution | Moyenne | p50 | p95 | **p99** | max | Pic de RAM | Coût du ciel |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1280 × 720 | 6,39 ms (**156 i/s**) | 6,35 | 7,44 | **7,96 ms** | 12,69 ms | 884 Mo | +0,95 ms |
| 1920 × 1080 | 9,57 ms (**104 i/s**) | 9,55 | 11,06 | **11,71 ms** | 15,05 ms | 912 Mo | +1,50 ms |

Le ciel et les nuages coûtent environ 1 à 1,5 ms par image sur cette carte intégrée ; il reste de la marge sur le seuil de 60 i/s (16,6 ms). Toujours : pas d'ombres, pas de textures, profil dev.

## Mise à jour : remorquage (remorqueur + câble) et turbulence (21/11/2026)
Même méthode avec --remorque commodore180 (le pilote automatique de remorquage tient le planeur derrière le remorqueur) : remorqueur en formes simples, câble de 16 segments dessiné en lignes, ciel et cumulus actifs.

| Résolution | Moyenne | p50 | p95 | **p99** | max | Pic de RAM |
|---|---:|---:|---:|---:|---:|---:|
| 1280 × 720 | 6,00 ms (**167 i/s**) | 6,04 | 6,99 | **7,51 ms** | 19,67 ms | 890 Mo |
| 1920 × 1080 | 9,15 ms (**109 i/s**) | 9,14 | 10,39 | **11,51 ms** | 18,42 ms | 917 Mo |

Coût de simulation par pas (profil elease) : point-masse 2,8 µs ; corps rigide avec turbulence 18,8 µs ; **remorquage complet (corps rigide + remorqueur + câble) 21,3 µs** pour une cible inférieure à 200 µs.

## Mise à jour : moto-planeur (mât, hélice, moteur) (21/11/2026)

Avec `--moto` (pilote automatique de montée, mât sorti, hélice en disque flou) en 1280 × 720 : **152 i/s**, moyenne 6,56 ms, p50 6,46, p95 7,75, **p99 10,31 ms**, max 18,83 ms, pic de RAM 889 Mo.
