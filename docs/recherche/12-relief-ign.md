# 12 — Relief réel de la région Lyon–Pilat (IGN)

*Rédigé le 21/11/2026. Ce qui est vérifié, ce qui ne l'est pas.*

## Source et licence
- **Donnée** : RGE ALTI® de l'IGN, servie par la Géoplateforme (`data.geopf.fr`, service WMS, couche `ELEVATION.ELEVATIONGRIDCOVERAGE`, projection Lambert-93, format BIL 32 bits). Accès testé le 21/11/2026 : réponse `200` ; première tuile (autour de 848 000 / 6 500 000, au sud-ouest de Corbas) à ≈ 252 m, cohérente avec la plaine lyonnaise.
- **Licence** : l'IGN a ouvert ses données publiques (BD ORTHO®, RGE ALTI®, BD TOPO®…) sous Licence Ouverte Etalab 2.0 au 1ᵉʳ janvier 2021 ([IGN, communiqué repris par ActuIA](https://www.actuia.com/index.php/en/news/the-igns-public-data-relating-to-topography-relief-and-visualization-of-the-territory-are-free-and-open-to-the-public/) ; [fiche data.gouv.fr du RGE](https://www.data.gouv.fr/fr/datasets/referentiel-a-grande-echelle-rge/)). Mention à conserver : « Source : IGN ». **Non vérifié** : les conditions d'usage propres au service Géoplateforme (quotas, usage intensif) : à relire sur geoservices.ign.fr avant toute distribution à grande échelle. Aucune donnée n'est versionnée dans le dépôt (`data/` est ignoré) : chacun la télécharge avec le script.
- L'accord avec l'IGN évoqué dans le brief n'est donc pas nécessaire pour le relief (licence ouverte) ; il le resterait pour tout usage hors licence ouverte.

## Ce que fait le code
- `tools/telecharger-mnt.ps1` : télécharge 132 tuiles de 257 × 257 nœuds (maille 25 m, 6,4 km de côté), soit une zone de 65 km × 70 km : du Pilat à l'ouest et au sud, à l'est lyonnais, au nord de Lyon. ≈ 35 Mo. Reprise automatique : les tuiles présentes sont conservées.
- `fg-zone::real::load_mosaic` : lit les tuiles (première ligne au nord → retournée), comble les « sans donnée », les range dans la `Mosaic` (erreur de quantification ≤ 0,05 m). Repère local : x est, y nord, origine = aérodrome de Lyon-Corbas. Hors zone : sol plat de repli.
- Client : `fg-rendu --lyon` (dossier `data/mnt` par défaut) ; `--pos x y` pour partir ailleurs (le Crêt de la Perdrix est à ≈ (−24 600, −31 800)).
- Mesure : altitudes de la zone 125 à 1 428 m (le Crêt de la Perdrix culmine à 1 432 m) ; 132 tuiles chargées en quelques centaines de millisecondes.

## Limites connues
- **Position de l'aérodrome** : 45,6542° N, 4,9136° E d'après une recherche web (autres sources : 45°39′15″ N, 4°54′48″ E, soit ≈ 70 m d'écart). À corriger sur l'AIP (fiche AD 2.LFHJ) ; l'altitude publiée est ≈ 199 m, le MNT donne ≈ 203 m à l'origine choisie. L'orientation réelle de la piste n'est pas reprise : les départs se font vers l'est.
- **Maille de 25 m** : le service rééchantillonne le MNT à 1 m ; la maille fine (1 à 5 m) autour des aérodromes viendra avec les niveaux de détail et le *streaming*.
- **Aucune imagerie** : les couleurs restent procédurales (damier de champs, teintes par altitude et pente). BD ORTHO® (photos aériennes) et BD TOPO® (bâti, forêts, eau) sont l'étape suivante.
- Pas de météo réelle : le climat ERA5 reste à faire.