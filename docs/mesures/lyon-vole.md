# Rapport « Lyon vole » — état au 22/11/2026

*Rédigé par l'agent qui gère le dépôt. Ce rapport dit ce qui marche, ce qui est mesuré, ce qui ne l'est pas, et ce qui reste à faire. Il ne compare **pas** le simulateur à Condor : aucune mesure comparative n'existe.*

## 1. Ce qu'on peut montrer aujourd'hui
Un vol à voile sur le **vrai relief et la vraie photo aérienne** de la région Lyon–Pilat : décollage remorqué dans l'axe de la piste de Corbas, montée derrière un remorqueur à IA, largage, vol libre dans des conditions tirées de 30 ans de climat ERA5, avec variomètre sonore, volets, train rentrant et ballast d'eau. Commandes : voir le [README](../../README.md).

```
tools\telecharger-mnt.ps1 ; tools\telecharger-ortho.ps1 ; tools\telecharger-climat.ps1
target\debug\fg-rendu.exe --lyon --remorque --sol --cap 0 --mois 7 --heure 14 --journee bonne
```

## 2. Mesures (ordinateur portable i7-1165G7, carte graphique intégrée Iris Xe, 16 Go, profil `dev`)
| Mesure | Valeur | Remarque |
|---|---|---|
| Terrain d'essai + planeur, 720p / 1080p | 184 i/s (p99 6,9 ms) / 124 i/s (p99 10,0 ms) | machine libre |
| + ciel et 256 cumulus | 156 i/s / 104 i/s | machine libre |
| + remorquage | 167 i/s / 109 i/s | machine libre |
| + moto-planeur | 152 i/s (720p) | machine libre |
| Relief IGN réel, ciel, planeur | 163 i/s (p99 8,6 ms) / 95 i/s (p99 12,3 ms) | machine libre |
| + photos aériennes, mipmaps, modèles 3D | 105 i/s (p99 23,1 ms), 720p | **Roblox en parallèle : non comparable**, à refaire machine libre |
| Mémoire résidente (pic) | 1,07 Go | relief + 150 Mo de photos décodées + modèles ; mémoire graphique non mesurée |
| Coût d'un pas de simulation (240 Hz) | 2,8 µs (point-masse) à 21 µs (rigide + câble) | cible < 200 µs |
| Disque (région de 65 × 70 km) | relief 33 Mo (BIL f32) → ≈ 3 à 4 Mo avec le codec 1 de tuile ; photos 12 Mo ; climat 26 Mo | codec : ×6,6 à ×11,5 selon l'erreur tolérée (5 à 25 cm) |

**Honnêteté** : les images/s du banc avec photos ne sont pas fiables (Roblox consommait 5,6 Go et du processeur pendant la mesure). Aucune mesure n'a été faite sur une machine moins puissante que celle-ci ; la question du PC minimal (Q2) reste ouverte.

## 3. Ce qui est validé par des tests (216 au 22/11)
Finesse maximale 56 ± 1,5 et chute minimale 0,47 m/s (calées sur le certificat de l'ASH 31 Mi), décrochage proche de la théorie, phugoïde stable, inversion de virage, convergence du pas fixe, rejeu exact bit à bit (schéma 10), vol normal identique bit à bit avant/après la vrille, loi des deux tiers de la turbulence, rupture du faible maillon, remorqueurs recalés sur leur montée publiée, décollage remorqué au sol (cap est et cap nord), ballast (décrochage en √masse), codec de tuile sans perte.

## 4. Ce qui n'est PAS validé (à lire avant de juger le réalisme)
- **Modèle de vol** : seules la finesse et la chute minimale sont ancrées sur des données publiées. Inerties, dérivées de stabilité, effet des volets, traînée du train : estimations **NON VÉRIFIÉES**. Aucun pilote d'ASH 31 n'a jugé le comportement.
- **Vrille** : approchée mais **entretenue** depuis le 22/11 (courbe de portance en plateau après décrochage, aile en 5 bandes par demi-aile) : sortie standard en 2 s, rotation de 0,92 rad/s (seuil visé 1,0) et chute de 28,8 m/s (seuil visé 28) : deux seuils du test d'entrée non atteints, test conservé en ignore. Voir docs/recherche/14-vrille.md. L'ASH 31 Mi étant interdit de vrille volontaire, aucune donnée réelle ne permet de caler.
- **Remorquage** : la montée du remorqueur (4–5 m/s) est probablement surestimée ; paramètres du câble et du faible maillon = hypothèses ; poussée statique et géométrie du train au roulage = estimations.
- **Climat** : `w*` est estimé (le flux de chaleur sensible n'est pas fourni par le service utilisé), seuils de classes non calés sur des vols réels, maille de 0,25° (pas de brises de vallée ni d'effet du Pilat).
- **Aérodrome** : position (190 m d'écart entre deux sources), QFU, sens de remorquage habituel : non confirmés.
- **Graphismes** : photos aériennes de 12,5 m par pixel (3 m autour de l'aérodrome), coutures entre niveaux de détail, textures non compressées sur le GPU, planeur et remorqueur en maillages procéduraux **inventés** (pas de cockpit, pas de textures).
- **Licences** : relief et photos de l'IGN (Licence Ouverte, conditions du service Géoplateforme non relues en détail) ; climat via l'API gratuite d'Open-Meteo (usage non commercial) : à revoir avant toute diffusion payante.

## 5. Ce qu'il faut de Mathis et du club (rien ne bloque, tout améliore)
Fiches de vol et de câble du club de Corbas (vitesse et hauteur de remorquage, faible maillon, longueur du câble), QFU et circuit officiels, traces IGC consenties pour caler `w*` et les thermiques, un pilote d'ASH 31 pour juger la tenue de vol, le PC minimal visé, l'accès au dépôt Veystralis.

## 6. Prochaines étapes (ordre de valeur)
1. Bâti et forêts en 3D (BD TOPO) — en cours.
2. Mesures sur machine libre (images/s, p99, mémoire graphique) et compression GPU des textures.
3. Vrille : caler sur un vol réel d'un planeur de même classe (efficacité de la direction, dièdre).
4. Cockpit et instruments en 3D d'après des photos réelles (Mathis), son du moteur et du vent.
5. Calage sur des vols réels (IGC, fiches du club).