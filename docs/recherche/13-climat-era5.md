# 13 — Climat de Lyon sur 30 ans (ERA5)

*Rédigé le 21/11/2026. Ce qui est vérifié, ce qui ne l'est pas.*

## Source et licence
- **Donnée** : réanalyse **ERA5** (Copernicus / ECMWF), 1995–2024, horaire, point de grille le plus proche de Lyon (45,75° N ; 5,0° E, maille de 0,25°, soit ≈ 12 km de Corbas). Récupérée par l'API d'archive d'[Open-Meteo](https://open-meteo.com/) (`archive-api.open-meteo.com`, modèle `era5`), un an par requête, par `tools/telecharger-climat.ps1` (≈ 13 Mo de CSV, rangé dans `data/climat/`, hors dépôt).
- **Mentions à conserver** : « Generated using Copernicus Climate Change Service information » et « Open-Meteo.com » (CC BY 4.0).
- **Réserve de licence (non résolue)** : l'API gratuite d'Open-Meteo est destinée à un usage **non commercial** ; à revoir avant toute diffusion payante. Alternative propre : le Climate Data Store de Copernicus (compte nécessaire) pour les mêmes variables.

## Variables utilisées
Température et point de rosée à 2 m, hauteur de couche limite (`boundary_layer_height`), rayonnement solaire descendant, nuages bas, vent et rafales à 10 m. **Non disponibles** par ce service : le flux de chaleur sensible (valeurs nulles) et le vent à 850 hPa.

## Méthode (`fg-atmo::climate`)
1. Chaque jour (10 776 jours complets) est classé d'après la hauteur de couche limite maximale entre 9 h et 16 h UTC et le rayonnement moyen : *médiocre* (< 700 m ou < 150 W/m²), *moyenne* (< 1 300 m), *bonne* (< 2 000 m), *excellente*.
2. Pour chaque mois et chaque classe : médiane horaire de la couche limite, du rayonnement, de la température et du point de rosée ; vent moyen.
3. `zi` = médiane de la couche limite ; base des cumulus = 125 m par degré d'écart température–point de rosée ; `w*` = (g/θ · H/(ρ c_p) · zi)^⅓ avec **H estimé à 25 % du rayonnement solaire descendant** ; déclenchement et turbulence déduits de `w*` par des relations simples.
4. Heure légale → UTC : +2 h d'avril à octobre, +1 h sinon (erreur d'une heure possible les semaines de changement d'heure).

## Mesures (échantillon réel, `cargo test -p fg-atmo climate -- --nocapture`)
| Mois | médiocre | moyenne | bonne | excellente | à 14 h, journée « bonne » |
|---|---|---|---|---|---|
| Janvier | 74,7 % | 20,7 % | 4,6 % | 0,0 % | zi 1 330 m, w* 1,41 m/s |
| Avril | 5,1 % | 33,9 % | 53,6 % | 7,5 % | zi 1 345 m, w* 1,88 m/s |
| Juillet | 2,3 % | 21,6 % | 55,2 % | 21,0 % | zi 1 350 m, w* 1,90 m/s |
| Octobre | 31,0 % | 53,4 % | 15,6 % | 0,0 % | zi 1 300 m, w* 1,56 m/s |

## Limites connues (à lire)
- **NON VÉRIFIÉ** : la fraction de 25 % pour le flux de chaleur, les seuils de classes, la correspondance `trigger` et `turbulence`. Aucun calage sur des traces IGC ni sur le vécu des pilotes du club : à faire.
- La couche limite ERA5 horaire est **bruitée** et peut être sous-estimée en été (elle donne des cumulus plus bas que l'expérience des pilotes). Une journée « bonne » de janvier (4,6 %) est probablement un artefact de mélange mécanique, pas de thermiques.
- La maille de 0,25° ne voit pas les brises de vallée (Rhône, Saône) ni l'effet du Pilat : le vent est une moyenne grossière.
- Le vent moyen d'un échantillon de journées de même classe est une **moyenne vectorielle** : elle sous-estime la force du vent d'un jour donné.