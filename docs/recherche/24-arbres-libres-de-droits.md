# 24 — Arbres libres de droits pour la vue avion

*Rédigé le 06/12/2026. Recherche faite par lecture directe des pages (curl, lecture seule) : WebSearch n'était pas disponible dans cette session. Aucun fichier de modèle téléchargé. Toute valeur non lue sur une page est marquée NON VÉRIFIÉ.*

## Méthode et limites
- Pages lues le 06/12/2026 (URL citées dans le tableau). Catalogue Poly Haven lu via l'API publique : `api.polyhaven.com/assets?t=models` (champs `polycount`, `lods`) et `api.polyhaven.com/files/<slug>` (formats et tailles).
- Bloqué : Sketchfab (page de recherche derrière un défi AWS WAF). Aucun modèle Sketchfab retenu, NON VÉRIFIÉ.
- Sans résultat exploitable : OpenGameArt (la page « Trees » est un concours d'art 2D, pas des modèles 3D) ; ambientCG (seulement des souches, `TreeStump`, `TreeEnd`, `TreeOrnament`) ; packs « Realistic Tree » gratuits (aucune page trouvée).
- Aucune page lue ne donne le nombre de triangles d'un arbre Quaternius ou Kenney : toute valeur de triangles est NON VÉRIFIÉE.
- Cortex n'était pas disponible dans cette session ; la recherche dans le dépôt a été faite par Grep.

## Tableau comparatif

| Pack | Source lue | Licence (phrase lue) | Formats | Arbres | Triangles / arbre | Style | Alpha / LOD | Verdict |
|---|---|---|---|---|---|---|---|---|
| Stylized Nature MegaKit (Quaternius, juil. 2024) | quaternius.com/packs/stylizednaturemegakit.html | « Free to use in personal, educational and commercial projects. (CC0 License) » ; mais « A portion of the kit is completely free » | FBX, OBJ, glTF ; `.blend` réservé à la version payante | 40 arbres sur 116 modèles ; « the tree leaves can be swapped between 7 different varieties » | NON VÉRIFIÉ | Stylisé (« Ghibli-inspired ») | Textures ; alpha NON VÉRIFIÉ ; LOD NON VÉRIFIÉ | Retenu pour les feuillus, sous réserve de la partie gratuite |
| Ultimate Stylized Nature (Quaternius, mai 2022) | quaternius.com/packs/ultimatestylizednature.html | « License CC0 » ; « free to use in personal and commercial projects » | FBX, OBJ, glTF, Blend | 63 modèles, « 60+ nature assets » ; nombre d'arbres NON VÉRIFIÉ | NON VÉRIFIÉ | Stylisé | « seamless textures and normal maps » ; alpha et LOD NON VÉRIFIÉS | Candidat (glTF natif) |
| Ultimate Nature Pack (Quaternius, juin 2019) | quaternius.com/packs/ultimatenature.html | « License CC0 » (lien vers creativecommons.org/publicdomain/zero/1.0/) | FBX, OBJ, Blend (pas de glTF) | 150 modèles, espèces NON VÉRIFIÉES | NON VÉRIFIÉ | NON VÉRIFIÉ | « Textured » ; alpha et LOD NON VÉRIFIÉS | À ouvrir avant décision (conversion FBX vers glTF) |
| Stylized Tree Pack (Quaternius, mai 2020) | quaternius.com/packs/stylizedtree.html | « License CC0 » | FBX, OBJ, Blend | 45 arbres | NON VÉRIFIÉ | « stylized animal crossing style trees » | NON VÉRIFIÉ | Écarté (style trop marqué) |
| Simple Nature Pack (Quaternius, déc. 2016) | quaternius.com/packs/simplenature.html | « License CC0 » | FBX, OBJ, Blend | 13 modèles (arbres, herbe, rochers, buissons) | NON VÉRIFIÉ | Basique | NON VÉRIFIÉ | Écarté (trop peu de variantes) |
| Nature Kit (Kenney) | kenney.nl/assets/nature-kit | « CC0 License » ; « Download this package (330 assets) for free, CC0 licensed! » | NON VÉRIFIÉ (non listés sur la page) | NON VÉRIFIÉ | NON VÉRIFIÉ | NON VÉRIFIÉ (étiquettes : nature, tree, rock, foliage) | NON VÉRIFIÉ | Retenu comme repli CC0 sans ambiguïté |
| Poly Haven, arbres scannés | polyhaven.com/license ; api.polyhaven.com | « Our assets are all licensed as CC0 » ; « You do not need to give credit or attribution when using them » | blend, glTF, FBX (+ textures JPG) | Pine Tree 01, Fir Tree 01, Island Tree 01 à 03, Tree Small 02, Jacaranda, jeunes plants (peu d'espèces européennes) | Pine Tree 01 : 17 427 094 ; Fir Tree 01 : 7 853 731 ; Island Tree 02 : 1 762 064 ; Jacaranda : 312 356 (`polycount`) | Réaliste (scan) | Textures PBR ; `lods = true` sur la plupart ; alpha NON VÉRIFIÉ | Écarté en l'état (polygones, poids) ; source pour cuire des imposteurs |
| Poly Pizza, modèles Quaternius et Poly by Google | poly.pizza/search/tree ; fiches `/m/<id>` | Quaternius : « Public Domain (CC0) » ; Poly by Google : « CC-BY 3.0 » (attribution) | FBX, GLTF, GLB (affichés sur la fiche) | Mélange ; ex. « Pine Trees » Quaternius (`oYtDty0fR6`, `w8ZaiYjK8C`) | NON VÉRIFIÉ | Variable | NON VÉRIFIÉ | Candidat conifères, à examiner fiche par fiche |

**Taille Poly Haven** : le `.bin` glTF du Pine Tree 01 pèse 948 849 556 octets (≈ 949 Mo) ; le `.blend` pèse ≈ 571 Mo (résolution 1k). Le lien du `.bin` pointe vers le dossier 8k : à confirmer. Tailles des packs Quaternius et Kenney : NON VÉRIFIÉ.

## Risques de licence
1. **Quaternius a publié un nouveau texte.** `quaternius.com/license.html` présente la « Quaternius Asset License (QAL) v1.0 », « Last updated: 8/28/2026 » : « You can use these assets, free of charge, in personal, educational, and commercial games and other projects, with no credit required. You just can't resell or redistribute the assets themselves as assets. » Les pages des packs affichent encore « License CC0 ». La QAL n'est pas la CC0 : la CC0 autorise la redistribution, la QAL l'interdit.
2. **Conséquence pratique.** Intégrer les modèles dans le jeu distribué est autorisé sans crédit (QAL §2). En revanche, déposer les fichiers `.glb`/`.fbx` dans un dépôt public, ou dans un pack d'assets, est une redistribution interdite (QAL §3a), même gratuite. Ne pas committer les modèles Quaternius dans un dépôt public.
3. **Version applicable.** QAL §7 : la version en vigueur au moment de l'obtention s'applique. Un pack obtenu avant la QAL reste sous l'ancien texte, qui n'a pas été lu ici. Garder une capture datée de la page au moment du téléchargement.
4. **MegaKit.** Seule une partie du kit est gratuite (« A portion of the kit is completely free »), le kit complet est sur la version payante. Ne pas supposer que tout le contenu est libre.
5. **Crédit obligatoire** pour les modèles « Poly by Google » (CC-BY 3.0) : auteur, licence, lien, mention de modification. À vérifier fiche par fiche.
6. **Interdiction de revendiquer la paternité** (QAL §3b) : ne pas présenter les assets comme les nôtres.
7. Kenney et Poly Haven : CC0 déclaré, sans obligation de crédit. Poly Haven a des CGU pour le site, pas pour les assets.

## Recommandation
- **Feuillus** : Quaternius Stylized Nature MegaKit (40 arbres, glTF natif, 7 variantes de feuillage, textures). Réserves : partie gratuite inconnue, proportion de conifères inconnue. Si la QAL pose problème (dépôt public), Kenney Nature Kit est le repli CC0 sans ambiguïté, à vérifier (formats, nombre d'arbres).
- **Conifères** : aucun pack lu ne documente un jeu de conifères européens à faible polygone. Candidat à ouvrir avant décision : Quaternius « Pine Trees » (fiches Poly Pizza `oYtDty0fR6` et `w8ZaiYjK8C`, CC0 affiché, FBX/glTF/GLB). Poly Haven Pine Tree 01 et Fir Tree 01 sont réalistes mais font 7,9 à 17,4 M de polygones : à réserver à la cuisson d'imposteurs ou de références.
- **Style** : un rendu stylisé (Quaternius, Kenney) suffit pour une vue à 2 km ; un rendu réaliste demanderait des imposteurs cuits à partir de Poly Haven.
- **Décision pour Mathis** : accepter la QAL (pas de dépôt public des fichiers bruts), ou n'utiliser que des assets en CC0 explicite (Kenney, Poly Haven).

## Ce qu'il faudrait faire côté code
- Instanciation : un maillage par espèce, instances GPU. `fg-zone::vegetation::scatter_trees` (`crates/fg-zone/src/vegetation.rs:303`) fournit déjà position, hauteur et type feuillu/conifère : à garder tel quel.
- LOD : trois niveaux (modèle complet, modèle réduit, billboard). Seuils de distance à mesurer, pas à décréter.
- Imposteurs : billboards en atlas pour le lointain, cuits hors dépôt à partir du modèle retenu.
- Conversion FBX/OBJ vers glTF/GLB hors dépôt ; ne pas committer les fichiers bruts (QAL §3a).
- Icosaèdres actuels : rendu non localisé (Grep négatif dans `crates/` sur « icosa » et « icosph ») ; à localiser dans `fg-rendu` avant remplacement.

## Non vérifié (à confirmer avant toute décision)
Triangles par arbre pour tous les packs Quaternius et Kenney ; tailles de téléchargement ; formats Kenney ; présence d'alpha et de LOD hors Poly Haven ; nombre de conifères du MegaKit ; contenu exact de la partie gratuite du MegaKit ; texte de licence des packs obtenus avant la QAL ; packs « Realistic Tree » et Sketchfab CC0.
