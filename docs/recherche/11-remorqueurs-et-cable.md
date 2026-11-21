# 11 — Remorqueurs et câble de remorquage : ce qui est sourcé, ce qui manque

*21/11/2026. Recherche web par l'agent (pages lues, pas seulement les extraits de recherche). Balises : **[Fait]** = lu sur la page citée ; **[Annonce]** = annonce de vente ou forum, faible confiance ; **MANQUE** = introuvable ici, à relever sur la fiche constructeur, le certificat de type (EASA/DGAC) ou le manuel de vol. Rien dans cette note n'est tiré de la mémoire de l'agent.*

## 1. Remorqueurs demandés ou courants en France

| Type | Moteur / puissance | Source |
|---|---|---|
| **Rallye Commodore 150** (MS.892) | Lycoming O-320, 150 ch **[Fait]** | [Wikipédia, SOCATA Rallye family](https://en.wikipedia.org/wiki/SOCATA_Rallye_family) |
| **Rallye Commodore 180** (MS.893) | Lycoming O-360-A3A, 180 ch **[Fait]** | idem |
| Rallye 235 (Gabier) | Lycoming O-540, 235 ch **[Fait]** ; certaines versions puissantes conçues comme remorqueurs, le 235 n'est pas nommé explicitement | idem |
| Waco Minerva (variante américaine du Commodore) | Franklin 220 ch **[Fait]** | [techno-science.net, Morane-Saulnier Rallye](https://www.techno-science.net/fr/definitions/morane-saulnier-rallye) |
| **Robin DR400/180R « Remo 180 »** | Lycoming O-360, 180 ch, hélice bipale à pas fixe, verrière claire de remorqueur **[Fait]** | [Wikipédia, Robin DR400](https://en.wikipedia.org/wiki/Robin_DR400) |
| Robin DR400/180RP « Remo 212 » | Porsche PFM 3200, 212 ch, hélice tripale **[Fait]** ; la page donne aussi un « Remo 200 » (IO-360, 200 ch, pas variable) dont le lien avec le Remo 212 n'est pas établi | idem |
| **Piper PA-25 Pawnee** | PA-25-150 : O-320 150 ch ; PA-25-235 : O-540 235 ch ; PA-25-260 : O-540 260 ch **[Fait]** | [Wikipédia, Piper PA-25 Pawnee](https://en.wikipedia.org/wiki/Piper_PA-25_Pawnee) |
| Piper PA-18 Super Cub, Wilga, Husky, Dornier Do 27 | **MANQUE** (aucune fiche lue) | — |

Le Commodore **existe donc bien à plusieurs puissances** : 150 ch (MS.892), 180 ch (MS.893) et, en variante américaine, 220 ch.

## 2. Masses, dimensions, performances lues

| Type | Masse à vide | Masse max | Vitesse max | Croisière | Montée | Surface alaire | Envergure | Longueur | Source et réserve |
|---|---|---|---|---|---|---|---|---|---|
| Commodore 180 (MS.893, fiche « 180 GT », Jane's 1976-77) | 570 kg | 1 050 kg | 240 km/h | 225 km/h | 3,85 m/s | 12,3 m² | 9,74 m | 7,24 m | Wikipédia SOCATA Rallye family **[Fait]** ; la fiche est étiquetée « 180 GT », pas explicitement le Commodore remorqueur |
| Commodore 150 (MS.892A) | 586 kg | 980 kg | **MANQUE** | **MANQUE** | **MANQUE** | **MANQUE** | **MANQUE** | **MANQUE** | annonce de vente d'un MS.892A **[Annonce]** relevée par recherche ; non relue à la source |
| DR400/180 Régent | 610 kg | 1 100 kg | 278 km/h | 260 km/h | **MANQUE** | 14,2 m² | 8,72 m | 6,96 m | Wikipédia Robin DR400 **[Fait]** |
| DR400 « Remo 180 » (hypothèse de colonne : DR400/180R) | 592 kg | 1 000 kg | 270 km/h | 230 km/h | **MANQUE** | 13,6 m² | 8,72 m | 6,96 m | idem ; l'attribution de la colonne n'est pas explicite sur la page |
| Pawnee B (PA-25-235) | 675 kg | 1 315 kg | 180 km/h | 160 km/h | 3,2 m/s | 17,0 m² | 11,02 m | 7,49 m | Wikipédia Piper PA-25 **[Fait]** (seule la variante B) |

Autres variantes (Pawnee 150 et 260, Rallye 235, Super Cub, etc.) : **MANQUE**. L'agent n'invente pas de valeur ; la simulation les marque « absent » tant qu'un document ne les fournit pas.

## 3. Câble et faible maillon (ce qui est sourcé)

- Guide FAA du vol à voile : la résistance du câble et de son attache côté planeur est comprise entre **80 % et 200 %** de la masse maximale certifiée du planeur ; le faible maillon côté remorqueur doit être plus fort que celui côté planeur, d'au plus 25 %, et pas plus de 2 fois la masse max du planeur **[Fait, via la recherche, non relu en entier]** ([FAA Glider Flying Handbook, ch. 6](https://www.faa.gov/regulations_policies/handbooks_manuals/aviation/glider_handbook/gfh_chapter_6.pdf)).
- Gliding New Zealand : les manuels de vol des planeurs fixent un câble de **500 à 900 kgf** ; faible maillon côté remorqueur de **300 à 500 daN** ([Gliding NZ AC3-02](https://gliding.co.nz/wp-content/uploads/currentdoc/AC3-02.pdf)).
- Longueurs de câble courantes : **40 à 60 m** (simple remorquage), 30 à 40 m (double) ([TOST, câble élastique](https://wingsandwheels.com/tost-aer-tow-rope-elastik.html)).
- **MANQUE** : règle européenne (SERA / Part-SFCL) sur le câble, vitesses de remorquage réglementaires, rigidité réelle (EA) des câbles en usage français. Les paramètres de `fg-vol::cable` restent donc des **hypothèses** (`CableParams::default`), à remplacer par des relevés du club (BIBLE Q4, Q5).

## 4. Ce que cela change pour le code
- Un **catalogue de remorqueurs piloté par des données**, où chaque valeur porte sa source et son statut, et où une valeur absente reste absente (`fg-vol::tug`).
- Des tests de **plausibilité** : à puissance croissante, la montée en remorquage croît ; un planeur plus lourd la réduit ; le modèle recalé sur la montée publiée la retrouve.
- À relever par Mathis ou le club : fiches de vol des remorqueurs réellement utilisés à Corbas (Q5), poids et vitesses de remorquage pratiquées, caractéristiques du câble et du faible maillon.

## 5. Premier résultat de simulation et réserve (21/11/2026)
Avec le Commodore 180 recalé sur la montée publiée de 3,85 m/s (à masse maximale, vitesse optimale) et un planeur de 540 kg à 110 km/h, la simulation donne une montée en remorquage d'environ **4 à 5 m/s** (câble de 60 m, tension médiane ≈ 0,95 kN, pic ≈ 2 kN). C'est **probablement trop optimiste** : un remorquage réel monte plutôt à quelques mètres par seconde (ordre de grandeur de praticiens, **non sourcé ici**). Causes possibles : la montée publiée est celle d'un moteur neuf à pleine puissance au meilleur taux, le rendement d'hélice à 110 km/h est plus faible, la traînée du câble et du sillage n'est pas modélisée, la masse d'exploitation (120 kg d'équipage et de carburant) est légère. **Ne pas présenter ce chiffre comme une performance du Commodore.** À remplacer par un relevé de remorquage du club (BIBLE Q4, Q5). La comparaison *relative* tient : à 80 s, le Commodore 150 est à 446 m et le 180 à 632 m dans la simulation.

## 6. Remorqueurs ajoutés le 21/11/2026 (pages lues)

| Type | Moteur / puissance | À vide | Masse max | Vitesse max | Montée | Surface | Envergure | Source |
|---|---|---|---|---|---|---|---|---|
| **Piper PA-18-150 Super Cub** | Lycoming O-320, 150 ch | 422 kg | 794 kg | 209 km/h | 4,9 m/s | 16,58 m² | 10,73 m | [Wikipédia](https://en.wikipedia.org/wiki/Piper_PA-18_Super_Cub) **[Fait]** ; la version 180 ch n'a pas de fiche sur la page |
| **PZL-104 Wilga 35A** | Ivchenko AI-14RA (étoile), 260 ch | 900 kg | 1 300 kg | 195 km/h | 5,5 m/s | 15,5 m² | 11,12 m | [Wikipédia](https://en.wikipedia.org/wiki/PZL-104_Wilga) **[Fait]** ; crochet de remorquage d'origine depuis 1968, vitesse de croisière absente |
| **Aviat Husky A-1C-180** | Lycoming O-360-A1P, 180 ch | 578 kg (train à roues) | 998 kg | 233 km/h | 7,6 m/s | 17,0 m² | 10,82 m | [Wikipédia](https://en.wikipedia.org/wiki/Aviat_Husky) **[Fait]** ; crochet de remorquage en option |
| **Dornier Do 27A** | Lycoming GO-480-B1A6, 275 ch | 985 kg | 1 570 kg | 250 km/h | ≈ 6,4 m/s **[Estimation]** | 19,4 m² | 12,0 m | [Wikipédia](https://en.wikipedia.org/wiki/Dornier_Do_27) **[Fait]** ; la page ne donne pas le taux de montée mais « 1 000 m en 2 min 36 s » (1 000 / 156 s) ; elle ne mentionne pas le remorquage de planeurs |

Autres variantes (Wilga 80, 2000, C ; Husky A-1B, A-1C-200 ; Super Cub 180 ch) : masses ou performances **MANQUENT**, elles ne sont pas dans le catalogue jouable. Les rendements d'hélice recalés sur ces montées publiées sont dans g-vol::tug (test le_recalage_retrouve_la_montee_publiee) ; la montée publiée d'un petit avion à pleine charge n'est pas la montée en remorquage réelle (voir §5).