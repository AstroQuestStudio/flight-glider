# Ressources ouvertes, crédits et provenance
## Stratégie
Candidat code : GPL-3.0-or-later après vérification des droits et dépendances. Les ressources indépendantes peuvent garder leurs licences (CC0, CC-BY, CC-BY-SA, GPL, Licence Ouverte 2.0, etc.). Ne pas remplacer arbitrairement une licence amont. GPLv2-only n'est pas compatible avec GPLv3 pour une œuvre combinée ; GPLv2+ et Apache 2.0 peuvent être combinées sous GPLv3. Voir https://www.gnu.org/licenses/gpl-faq.html et https://www.apache.org/licenses/GPL-compatibility. Pour toute distribution, conserver notices, auteurs, texte des licences, sources correspondantes et modifications requises ; crédits visibles dans le jeu ET fichiers de distribution. Vérifier la compatibilité des œuvres combinées et distinguer agrégation indépendante. Le caractère associatif ne dispense pas de ces obligations.

## Pistes prioritaires (pas des autorisations automatiques)
| Source | Usage potentiel | Contrôle obligatoire |
|---|---|---|
| https://github.com/viktorradnai/flightgear-ask21 | ASK21, cockpit, instruments, animations | Registre existant indique GPLv2+ ; vérifier COPYING, chaque fichier, textures, auteurs et versions |
| https://github.com/FGMEMBERS/DG-101G | DG101G réel, WT9 existant | Idem ; jamais substituer au DG500 |
| https://github.com/FGMEMBERS/asw20 | ASW20 réel | Idem ; jamais substituer à ASH31 ou Discus |
| https://github.com/FlightGear/flightgear et https://github.com/FlightGear/fgdata | catalogue, scripts et interfaces de référence | rechercher modèles complets par type, licences par répertoire |
| https://github.com/JSBSim-Team/jsbsim | modèle de vol et comparaisons | vérifier licence/version et données aéronef séparément ; bench avant adoption |
| https://github.com/XCSoar/XCSoar | interopérabilité, avionique | vérifier licence avant copie ; privilégier protocoles |
| https://ambientcg.com et https://polyhaven.com | matériaux et props | vérifier licence par asset, importer sources et attribution si requise |
| https://www.data.gouv.fr/datasets/referentiel-a-grande-echelle-rge | BD ORTHO, RGE ALTI, BD TOPO | Licence Ouverte, version et attribution IGN par couche |
| https://www.ign.fr/institut/des-donnees-et-logiciels-ouverts-au-service-de-la-nation | FLAIR/PureForest, données nationales | vérifier conditions spécifiques |
| https://commons.wikimedia.org | références photos/illustrations | licence fichier, auteur, attribution, droits de modification |
| https://www.tripo3d.ai/terms et https://www.tripo3d.ai/help/privacy-policy/how-to-use-tripo-models-commercially | génération de props et ébauches | droits plan payant/conditions à la date de génération ; droits de l'image d'entrée distincts |

Google Images est un moteur de recherche, non une licence. Mettre les images existantes d'origine inconnue en quarantaine de distribution et ne pas les téléverser à Tripo sans droits suffisants ; rechercher la page originale et la licence, remplacer les fichiers bloqués. Même une image générée n'établit pas l'exactitude de la forme ou la titularité de droits. Pas de scans de manuels non autorisés dans le repo public ; références, données factuelles et liens documentés.
## Registre et crédits
Étendre assets/REGISTRE.md ou un manifeste machine : asset_id, URL amont, auteur, commit/date, hash, SPDX ou LicenseRef, droits de modification/redistribution, fichier source, modifications, attribution exacte, preuve et statut (approved/quarantine/rejected). Générer THIRD_PARTY_NOTICES et écran Crédits à partir de ce registre. Bloquer les releases publiques si un asset embarqué est non approuvé. Ne pas importer de fichiers d'origine douteuse pour gagner du temps.
