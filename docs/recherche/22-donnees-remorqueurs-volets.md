# 22 — Données sourcées des remorqueurs pour un modèle 6 ddl avec volets

*01/12/2026. Recherche web par l'agent, pour préparer un remorqueur à 6 degrés de liberté avec volets (`fg-vol::tug` est aujourd'hui un point-masse énergétique). Aucune valeur n'est tirée de la mémoire de l'agent : chaque chiffre vient d'un document ouvert pendant cette recherche. Les PDF ont été lus par extraction de texte ; les tableaux dont la mise en page était ambiguë (TCDS Rallye p. 26-27, TCDS DR400 p. 114, TCDS Wilga p. 54) et les manuels scannés (DR400/180, Super Cub) ont été relus **sur une image de la page**, donc avec un risque de lecture humaine. Aucun PDF n'est versionné : les liens sont donnés.*

## 0. Légende de fiabilité

| Étiquette | Sens |
|---|---|
| **[C]** | **Donné par le constructeur ou l'autorité** : fiche de type certificat (TCDS EASA ou FAA), manuel de vol, brochure ou site du constructeur. |
| **[G]** | **Lu sur un graphique du manuel.** *Aucune* valeur de ce document n'est dans ce cas : les abaques de performance des manuels n'ont pas pu être obtenus (voir §4). |
| **[D]** | **Déduit** par l'agent à partir de valeurs [C] (calcul montré). Jamais une mesure. |
| **[S]** | **Secondaire** : Wikipédia (qui reprend Jane's), compilation UIUC, flugzeuginfo.net, ou **calcul XFOIL** d'airfoiltools. Utile pour orienter, **pas pour caler un modèle**. |
| **absent** | Rien trouvé dans une source lue. La valeur n'est pas déduite. |

Un chiffre « à vide » ou « de décrochage » **sans masse, sans configuration (volets, moteur) ni vitesse indiquée ou calibrée** n'est pas compté comme renseigné.

## 1. Sources (toutes ouvertes pendant la recherche)

| Réf. | Document | Lien | Pages utilisées |
|---|---|---|---|
| **S1** | EASA TCDS **EASA.A.379**, MS 890 et Rallye 235, édition 07 du 24/04/2026 (Daher) | <https://www.easa.europa.eu/en/downloads/7154/en> (le numéro de téléchargement pointe toujours la dernière édition) | MS 892 : p. 16-19 ; MS 893 : p. 23-27 ; Section F, Note 5 (remorquage) : p. 48-50 |
| **S2** | EASA TCDS **EASA.A.367**, DR 200/300/400, édition 05 du 16/10/2023, **section AA (DR 400/180 R)** | <https://www.easa.europa.eu/lv/downloads/7170/en> | p. 110-115 |
| **S3** | **Flight Manual DR400/180** (CEAPR, doc 1001587GB, édition 12, révision 7, mars 2013 ; **Régent, pas 180R**), exemplaire scanné | <https://www.aecaosta.it/wp-content/uploads/FM-00081-ENG-DR400-180-VDAG.pdf> | pages du manuel 1.03, 1.04, 5.02, 7.14, 7.16, 7.17 |
| **S4** | FAA TCDS **2A8** révision 22 du 25/03/2008 (PA-25, PA-25-235, PA-25-260) | <https://dyzz9obi78pm5.cloudfront.net/app/image/id/615b7061b50d81c6527b23d5/n/2a8.pdf> (copie tierce de la fiche FAA : à confirmer dans le DRS de la FAA) | p. 2-3 |
| **S5** | Brochure Piper « The Piper AG Planes » (1978), Pawnee D 235, tableau des caractéristiques | <https://www.ggarchives.com/BangorPunta/PiperAircraft/AGPlanes-AgriculturalAircraft-1978.html> | page non paginée. **Lue par un outil de résumé, pas relue à l'œil : à reconfirmer.** Variante D (les Pawnee B du catalogue sont plus anciennes). |
| **S6** | FAA TCDS **1A2** révision 38 du 07/08/2006 (PA-18, dont « 150 ») | <https://dyzz9obi78pm5.cloudfront.net/app/image/id/615b7002e63f1db3487b2534/n/1a2.pdf> (copie tierce) | p. 4-6 |
| **S7** | Piper **Super Cub 150, manuel d'information** (« PA-18 Information Manual », édition non datée dans l'exemplaire) | <https://supercubproject.com/downloads/PA-18_Information_Manual.pdf> | Section I p. 1-2 (pages scannées lues sur image) ; Section II (volets) ; Section III « Takeoff, Climb and Stalls » |
| **S8** | EASA TCDS **EASA.A.061**, PZL-104 Wilga, édition 05 du 25/08/2022, **section G (35, 35A)** | <https://www.easa.europa.eu/hr/downloads/7403/en> | p. 51-56 |
| **S9** | EASA TCDS **EASA.IM.A.294**, Aviat A-1 « Husky », édition 4 du 12/03/2016, **section D (A-1C-180)** | <https://www.easa.europa.eu/en/downloads/7200/en> | p. 25-28 |
| **S10** | Aviat Aircraft, page constructeur « Husky 180 Horse Power » (tableaux Specs et Performance) | <https://aviataircraft.com/husky-180hp/> | page lue le 01/12/2026 (HTML brut) |
| **S11** | Lednicer, « The Incomplete Guide to Airfoil Usage » (UIUC, compilation de seconde main) | <https://m-selig.ae.illinois.edu/ads/aircraft.html> | entrées Socata MS 892/893, Robin DR 400/180 et /180R, Piper PA-18 et PA-25, PZL 104 Wilga, Aviat Husky, Dornier Do 27 |
| **S12** | NACA Report 824, Abbott, von Doenhoff, Stivers, *Summary of Airfoil Data* (1945) | <https://ntrs.nasa.gov/api/citations/19930090976/downloads/19930090976.pdf> (25 Mo, non versionné) | p. 30 (pente de portance) |
| **S13** | airfoiltools.com, polaires **XFOIL** Re = 10⁶, Ncrit = 9, M = 0 (prédiction, pas mesure) | <http://airfoiltools.com/polar/details?polar=xf-usa35b-il-1000000> ; idem `xf-naca2415-il-1000000`, `xf-naca23018-il-1000000`, `xf-naca23012-il-1000000` | polaires complètes (points α, CL, CD) |
| **S14** | Wikipédia (SOCATA Rallye family, Robin DR400, PZL-104 Wilga, Aviat Husky, Dornier Do 27) | adresses déjà citées dans `docs/recherche/11` ; Do 27 : Jane's 1959-60 | surtout les données de Jane's, souvent d'une autre variante |
| **S15** | flugzeuginfo.net (K. Palt) : Pawnee, Wilga, Do 27 | <https://www.flugzeuginfo.net/acdata_php/acdata_do27_en.php> | recoupement uniquement |

## 2. Matrice « remorqueur × grandeur » : état de chaque case

Lettres : **C** constructeur/autorité, **D** déduit, **S** secondaire ou calculé, **½** partiel (voir fiche), **–** absent. Le détail, la valeur et la page de chaque case sont au §3.

| Grandeur | Commodore 180 | Commodore 150 | DR400/180R | Pawnee 235 | Super Cub 150 | Wilga 35A | Husky A-1C-180 | Do 27A |
|---|---|---|---|---|---|---|---|---|
| Surface alaire | C | C | C | C | C | C | C | S |
| Envergure | C | C | C | C | C | C | C | S |
| Masse max | C | C | C | C | C | C | C | S |
| Masse à vide | S | – | S | C | C | S | C | S |
| Vs volets rentrés | – | – | – | – | C | – | – | – |
| Vs volets sortis | – | – | – | C | C | – | C | – |
| Vitesse de montée (Vy) | C | C | – | – | C | – | – | – |
| Taux de montée | S | – | – | C | C | S | C | D |
| VFE | C | C | C | C | C | C | C | – |
| Crans de volets (nombre, angles) | ½ | ½ | C | ½ | ½ | ½ | – | – |
| Profil d'aile | S | S | S | S | S | S | C | S |
| CLmax du profil | – | – | – | S | S | S | S | S |
| Pente de portance du profil | – | – | – | S | S | S | S | S |
| CD0 (CDmin) du profil | – | – | – | S | S | S | S | S |
| Puissance | C | C | C | C | C | C | C | S |
| Hélice | C | C | C | C | C | C | C | S |

**Décompte (16 grandeurs × 8 remorqueurs = 128 cases)**

| Statut | Cases | Part |
|---|---|---|
| Constructeur ou autorité [C] | 57 | 44,5 % |
| Partiel [C] (angle max connu, nombre de crans ou angle intermédiaire absent) | 5 | 3,9 % |
| Secondaire ou calculé [S] | 33 | 25,8 % |
| Déduit [D] | 1 | 0,8 % |
| **Absent** | 32 | 25,0 % |
| **Renseignées, toutes natures (C + ½ + S + D)** | **96 / 128** | **75,0 %** |
| **Renseignées par une source primaire (C + ½)** | **62 / 128** | **48,4 %** |

Par remorqueur, cases primaires (C, ½) sur 16 : Super Cub 12, Husky 10, Pawnee 10, DR400/180R 7, Commodore 180 8, Commodore 150 8, Wilga 7, Do 27A 0. Les 33 cases [S] sont surtout le profil d'aile et sa polaire calculée (15 cases) : **aucune polaire mesurée n'a été trouvée sous forme de texte** (§4).

## 3. Fiches par remorqueur

Les masses sont en kg, les vitesses en km/h (conversions faites par l'agent : 1 mph = 1,609 km/h, 1 kt = 1,852 km/h, 1 ft = 0,3048 m, 1 lb = 0,4536 kg, 1 ft² = 0,0929 m²).

### 3.1 Rallye Commodore 180 (MS 893) et Commodore 150 (MS 892)

| Grandeur | MS 893 (180 ch) | MS 892 (150 ch) | Statut, source |
|---|---|---|---|
| Surface alaire | 12,28 m² | 12,28 m² | [C] S1 p. 23 (MS 893), p. 16 (MS 892) ; le catalogue du simulateur dit 12,3 (Jane's « 180 GT »), compatible |
| Envergure | 9,740 m (grands saumons) ou 9,600 m (petits) | idem | [C] S1 p. 23 et p. 16 |
| Masse max au décollage | 1 050 kg (atterrissage 1 000 kg) | 980 kg | [C] S1 p. 25 et p. 18 |
| **Masse max en remorquage** | **780 kg** | **760 kg** | [C] S1 Note 5, p. 48. **Très inférieure à la masse max de la fiche.** Le simulateur la connaît depuis le 18/12/2026 (`TugKind::tow_limits`, `TowSetup::ecarts_au_certificat`) : il signale, il n'interdit rien. |
| Masse max du planeur remorqué | 600 kg | 500 kg | [C] S1 Note 5, p. 49-50 |
| Masse à vide | absent dans la TCDS ; 570 kg (Wikipédia, fiche « 180 GT » de Jane's 1976-77) | absent ; 586 kg d'une annonce de vente non relue | [S] / absent |
| Vitesse de décrochage | absent (92 km/h pour le « 180 GT » dans Wikipédia/Jane's, sans masse ni configuration : **non utilisable**) | absent | absent |
| Vitesse minimale de remorquage | 100 km/h (54 kt) | 100 km/h | [C] S1 Note 5, p. 49-50 |
| Vitesse optimale de montée en remorquage | 110 à 115 km/h, volets rentrés (cellule unique du tableau, valable pour toute la colonne MS 890-894) | idem | [C] S1 Note 5, p. 49-50 |
| Plage de vitesse de remorquage | 100 < IAS < 120 km/h selon les limites du planeur | idem | [C] S1 Note 5, p. 49 |
| Taux de montée | 3,85 m/s (Jane's via Wikipédia, masse et conditions non données) | absent | [S] |
| VFE | 162 km/h (87 KIAS) | 162 km/h (87 KIAS) | [C] S1 p. 25 et p. 18 |
| VNE / VNO / VA | 290 / 250 / 210 km/h | idem | [C] S1 p. 25 et p. 18 |
| Volets | rentrés 0°, sortis **30° (+1°)** ; **nombre de crans : absent** (la fiche ne donne que la déflexion maximale) | idem | [C] S1 p. 27 (relu sur image) et p. 19 |
| Gouvernes | profondeur −28° / +25° (MS 893 A, B), +25° / −20° (E) ; ailerons +17° / −13° ; direction ±30° ; compensateur 20° / 28° | idem | [C] S1 p. 26-27 |
| Profil d'aile | NACA 63A416 | NACA 63A416 | [S] S11 (« Socata MS 893 Rallye Commodore 180 », « MS 892 Rallye Commodore 150 ») |
| Moteur | Lycoming O-360-A1A/A2A/A3A/A4A, 180 ch (135 kW) à 2 700 tr/min | Lycoming O-320-E2A, 150 ch (112 kW) à 2 700 tr/min | [C] S1 p. 23 et p. 16 |
| Hélice | Sensenich M76 EMM / 76 EM8 54-60 (1,93 m), McCauley 1A200FA8044/8046 (2,03 m, 2 300 tr/min statiques), Hartzell HC-C2YK-1B/7666A-2 (1,88 m, **pas variable** 11°30′ à 31°) | McCauley 1C172MGM 7650/7652 (1,93 m, A.150 et B.150 seulement) ; Sensenich M74DM 054-058 (1,88 m, 2 250-2 450 tr/min statiques) | [C] S1 p. 24 et p. 17 |

### 3.2 Robin DR400/180R « Remo 180 » (et, pour mémoire, DR400/180 Régent)

| Grandeur | DR400/180R (section AA de S2) | Statut, source |
|---|---|---|
| Surface alaire | 13,60 m² | [C] S2 p. 112 |
| Envergure | 8,72 m | [C] S2 p. 112 |
| Masse max | 1 000 kg (décollage et atterrissage) ; catégorie utilitaire 910 kg | [C] S2 p. 113 |
| Masse max remorqueur et planeur | « limitées par la performance minimale de montée », **sans chiffre** dans la TCDS ; renvoi au manuel de vol | [C] S2 p. 113 : valeurs absentes |
| Masse à vide | absent ; 592 kg « Remo 180 » (Massé, *Avions Robin*, via Wikipédia, attribution non explicite) | [S] |
| Vitesse de décrochage (volets rentrés, sortis) | **absent pour la 180R**. Pour la **180 Régent** (masse max 1 100 kg), voir ci-dessous | absent |
| Vy, taux de montée | absent (un supplément du manuel DR400/120D-140B-180R-200R-RP cite 76 KIAS, premier cran, mais ce document n'a pas été ouvert) | absent |
| VFE | 170 km/h (92 kt) ; VNE 308 km/h ; VNO et VC 260 km/h ; VA 215 km/h | [C] S2 p. 113 |
| Volets | **2 crans : 15° (tolérance ±5° affichée) et 60° (tolérance −5° / +0° ou +3°, lecture ambiguë)** | [C] S2 p. 114 (relu sur image) |
| Gouvernes | profondeur +9°30′ / −12° ; ailerons +15° / −10° (neutre 2°) ; direction 25° | [C] S2 p. 114 |
| Profil d'aile | « NACA 430113.5 » (faute de frappe probable pour 43013.5) dans S11. **La Régent, elle, est « NACA 23013.5 modifié »** | [S] pour la 180R ; [C] pour la Régent (S3 p. 1.03) |
| Moteur | Lycoming O-360-A3A ou O-360-A1P ; **puissance non écrite dans la TCDS** (180 ch à 2 700 tr/min dans le manuel de la 180 Régent, p. 1.05) ; régime continu limité à 2 600 tr/min par le bruit | [C] S2 p. 112, S3 |
| Hélice | Sensenich 76 EM8 S5-0-54/58/64, 1,93 m, bipale, pas fixe ; Hoffmann HO 27 HM 180/138 (Evra, 1,80 m) | [C] S2 p. 112 |

**DR400/180 Régent, manuel de vol S3** (autre version : 14,2 m², 1 100 kg ; elle sert de **référence qualitative** pour les volets, pas de valeur de la 180R) :

| Grandeur | Valeur | Source |
|---|---|---|
| Profil, allongement, dièdre | NACA 23013.5 modifié, allongement 5,35, dièdre 14° aux saumons | [C] S3 p. 1.03 |
| Surface alaire, envergure | 14,2 m² (152,86 ft²), 8,72 m | [C] S3 p. 1.03 |
| Volets (chacun) | 0,33 m², 2,02 m d'envergure, donc **corde moyenne ≈ 0,16 m, soit environ 10 % de la corde moyenne de l'aile (1,63 m)** | [C] S3 p. 1.04 ; le rapport est **[D]** |
| Ailerons (chacun) | 0,57 m², 1,62 m d'envergure | [C] S3 p. 1.03 |
| Empennage horizontal, vertical | gouverne et stabilisateur horizontaux 2,88 m² (dont 0,26 m² de compensateur), envergure 3,20 m ; empennage vertical 1,63 m² (dérive 1 m², gouverne 0,63 m²) | [C] S3 p. 1.04 |
| **Décrochage à 1 100 kg, moteur au ralenti** | **volets rentrés 105 km/h (57 kt)** ; cran de décollage 99 (53) ; cran d'atterrissage 95 (51) ; à 30° d'inclinaison 113 / 106 / 102 ; à 60° 148 / 140 / 134 | [C] S3 p. 5.02 |
| **Remorquage : masses 760 / 850 / 1 000 kg** | décrochage « avec le premier cran » 87 / 92 / 100 km/h ; vitesse minimale de remorquage 115 / 120 / 130 ; vitesse minimale du planeur en remorque 140 / 145 / 160 | [C] S3 p. 7.16-7.17 |
| **Montée au sol à Vr** | **sans planeur 7,2 / 6,2 / 4,9 m/s ; avec planeur, conditions extrêmes (FAR 23.65b) 2,75 / 2,9 / 3,15 m/s** | [C] S3 p. 7.17 |
| Planeur remorquable | masse max pour Vz = 0,7 m/s : 915 / 710 / 370 kg ; pour Vz = 1,7 m/s : 710 / 555 / 295 kg | [C] S3 p. 7.16 |
| Procédure de remorquage | premier cran de volets jusqu'à Vi = 140 km/h, puis volets rentrés, pleine puissance en montée ; câble : rupture 1 000 daN maximum, au moins 0,8 fois la masse du planeur | [C] S3 p. 7.14, 7.16 |

### 3.3 Piper PA-25-235 Pawnee

| Grandeur | Valeur | Statut, source |
|---|---|---|
| Surface alaire, envergure | 183 ft² (17,0 m²) ; 36,2 ft (11,03 m) | [C] S5 (Pawnee D, résumé automatique) ; TCDS S4 ne les donne pas |
| Masse max | 2 900 lb (1 315 kg) | [C] S4 p. 2 |
| Masse à vide | 1 576 lb (715 kg) sans épandage ; 1 623 (736) épandeur ; 1 638 (743) pulvérisateur | [C] S5 (variante D ; le simulateur utilise 675 kg, valeur Wikipédia de la variante B) |
| Vitesse de décrochage | **61 mph (98 km/h) à la masse max, volets sortis** ; 46 mph (74 km/h) « comme habituellement posé », à 1 700 lb ; volets rentrés : absent | [C] S5 ; état du moteur non précisé |
| Taux de montée | 700 ft/min (3,56 m/s) sans équipement d'épandage ; 500 (épandeur), 630 (pulvérisateur) | [C] S5 (le simulateur : 3,2 m/s) |
| VFE, VNE, VNO, VA | 109 mph CAS (175 km/h) ; 156 mph (251 km/h) ; 124 mph ; 120 mph | [C] S4 p. 2 |
| Volets | déflexion max **57°** ; trois positions (haut, moitié, bas) d'après un manuel du propriétaire scanné dont je n'ai vu que l'extrait de recherche ; **angle intermédiaire absent** | [C] S4 p. 3 ; crans non relus |
| Profil d'aile | USA 35B | [S] S11 |
| Moteur | Lycoming O-540-B2B5 ou B2C5, 235 ch à 2 575 tr/min | [C] S4 p. 2 |
| Hélice | McCauley 1A200-FA (82,3 à 84 in, pas fixe, 2 250-2 350 tr/min statiques) ou 1P235-AFA | [C] S4 p. 2-3 |

### 3.4 Piper PA-18-150 Super Cub (le mieux documenté)

| Grandeur | Valeur | Statut, source |
|---|---|---|
| Surface alaire, envergure | 178,5 ft² (16,58 m²) ; 35,3 ft (10,76 m) | [C] S7 Section I p. 2 (le catalogue : 10,732 m, légère différence) |
| Masse max | 1 750 lb (794 kg) normale ; 1 500 lb en utilitaire | [C] S6 p. 4 ; S7 p. 1 |
| **Masse à vide** | **998 lb (453 kg)** | [C] S7 p. 1. **Contredit le catalogue du simulateur (422 kg, Wikipédia).** |
| Vitesse de décrochage | **43 mph (69 km/h) volets sortis**, à la masse max, moteur réduit ; **volets rentrés : « environ 4 mph de plus »**, soit ≈ 47 mph (76 km/h) | [C] S7 p. 1 et Section III ; la différence est approximative |
| Vy, taux de montée | 75 mph (121 km/h) à la masse max ; **960 ft/min (4,88 m/s)** ; meilleur angle à 45 mph ; vitesse max 130 mph, croisière 115 mph | [C] S7 p. 1 |
| VFE, VNE, VA | 85 mph (137 km/h) ; 153 mph (246 km/h) ; 96 mph | [C] S6 p. 4 |
| Volets | 0° rentrés, **50° ± 2°** sortis ; **levier à 3 positions (haut, moitié, bas)** ; angle de la position intermédiaire absent ; décollage conseillé volets rentrés puis pleins volets vers 30-35 mph | [C] S6 p. 6 ; S7 Section II |
| Profil d'aile | USA 35B | [S] S11 |
| Moteur et hélice | Lycoming O-320, 150 ch à 2 700 tr/min ; Sensenich 74-DM-56 (pas 56 in, diamètre max 74 in, **pas fixe**) | [C] S6 p. 4 ; S7 Section I p. 2, Section II |

### 3.5 PZL-104 Wilga 35A

| Grandeur | Valeur | Statut, source |
|---|---|---|
| Surface alaire, envergure, corde moyenne | 15,57 m² ; 11,12 m ; **CMA 1,4 m** | [C] S8 p. 52 (le catalogue : 15,5 m²) |
| Masse max | 1 230 kg ; **1 300 kg** pour les numéros de série 85218 et suivants | [C] S8 p. 53 |
| Masse à vide | absent (900 kg Wikipédia/Jane's) | [S] |
| Décrochage | **absent** : les chiffres lus ailleurs (56, 66, 89, 140 km/h) se contredisent et n'ont pas de source primaire | absent |
| Vitesses limites | VNE 279 km/h (151 kt) ; VNO 228 ; VA 160 ; **VFE 130 km/h (70 kt)** ; les limites de remorquage sont dans le manuel de vol, non obtenu | [C] S8 p. 53 |
| Volets | déflexion max **44°** ; **nombre de crans absent** ; **bec de bord d'attaque** (« slat » : le plan de référence est tangent au bec) | [C] S8 p. 53-54 (relu sur image) ; l'existence de becs et de volets à fente vient aussi de Wikipédia |
| Remorquage | jusqu'à 3 planeurs, 1 125 kg au total, 650 kg au plus pour un seul ; **vitesse de remorquage absente** | [C] S8 Note 3, p. 56 |
| Profil d'aile | NACA 2415 | [S] S11 (les becs changent la forme du bord d'attaque : la polaire du 2415 nu est une approximation) |
| Taux de montée | 5,5 m/s (Wikipédia/Orbis 1985) ; 378 m/min (flugzeuginfo) | [S] |
| Moteur et hélice | Ivchenko AI-14RA ; **260 ch au décollage (5 min, 2 350 tr/min)** ; 220 ch en continu (2 050 tr/min) ; hélice US 122 000 hydraulique à **vitesse constante**, 2 pales, 2,65 m | [C] S8 p. 52 |

### 3.6 Aviat Husky A-1C-180

| Grandeur | Valeur | Statut, source |
|---|---|---|
| Surface alaire, envergure | 183 ft² (17,0 m²) ; 35 ft 6 in (10,82 m) ; la TCDS écrit « voir manuel de vol » | [C] S10 ; S9 p. 25 |
| Masse max | **998 kg (2 200 lb)** à la TCDS ; **2 250 lb (1 021 kg)** sur la page du constructeur : **conflit non résolu** | [C] S9 p. 26 ; S10 |
| Masse à vide | 1 275 lb (578 kg) | [C] S10 |
| Décrochage | **53 mph (85 km/h) volets sortis, moteur réduit ; 43 mph (69 km/h) volets sortis, moteur en marche** ; masse non précisée ; volets rentrés : absent | [C] S10 |
| Taux de montée | **1 500 ft/min (7,62 m/s) à 2 000 lb (907 kg)**, donc pas à la masse max | [C] S10 |
| VFE, VNE, VNO, VA | 70 KIAS (130 km/h, 80 mph) ; 133 KIAS (246 km/h) ; 103 KIAS ; 98 KIAS | [C] S9 p. 26 |
| Volets | nombre de crans et angles : **absents** | absent |
| Profil | « Modified Clark Y / USA 35B » | [C] S10 ; [S] S11 |
| Moteur et hélice | Lycoming O-360-A1P, 180 ch, 2 700 tr/min ; Hartzell HC-C2YR-1N/N7605, **vitesse constante**, 66-76 in, pas 10,5° à 29° | [C] S9 p. 26 ; S10 |
| Remorquage | approuvé avec un crochet (Aviat dessin 35572) ; pas de masse de planeur dans la fiche | [C] S9, Notes |

### 3.7 Dornier Do 27A

**Aucune source primaire** (ni TCDS EASA, ni manuel de vol, ni fiche LBA) n'a été trouvée : la Musterzulassung date de 1957 et le Kennblatt n'est pas en ligne dans ce que j'ai pu consulter. Le tableau ne contient donc que du **[S]** : surface 19,4 m², envergure 12,0 m (Jane's 1959-60 via Wikipédia ; flugzeuginfo.net donne la même surface), masse max 1 570 kg (Jane's) contre 1 850 kg (flugzeuginfo : variantes différentes), à vide 985 ou 1 200 kg, profil **NACA 23018** (S11 et Wikipédia), moteur Lycoming GO-480-B1A6, hélice Hartzell bipale à vitesse constante de 2,48 m.

**Piège relevé** : Wikipédia (Jane's 1959-60) donne un décrochage de **58 km/h**. À 1 570 kg et 19,4 m², cela implique un **CLmax ≈ 5,0** [D] (calcul §5.1), impossible même avec des becs et des volets à double fente. Cette valeur est celle d'une autre configuration ou d'une autre variante : **à ne pas utiliser**. Le Do 27 est un candidat à abandonner du catalogue jouable tant qu'un manuel de vol ne vient pas (§6).

## 4. Polaires du profil : ce qui existe

Seuls les calculs XFOIL d'airfoiltools (S13) sont sous forme exploitable. Ils sont **2D**, à **Re = 10⁶** (le vol réel est à Re ≈ 2-4 × 10⁶), **sans volets**, et le CLmax lu à l'α de la fin de la courbe est **optimiste** (XFOIL prolonge la portance après le décrochage). Pente par régression de α = −2° à +6° ; CDmin = minimum de la polaire.

| Profil (remorqueurs) | CLmax XFOIL | Pente (par rad) | CDmin | Remarque |
|---|---|---|---|---|
| USA 35B (Super Cub, Pawnee, Husky) | 1,66 (α 14,5°) | 6,27 | 0,0061 | [S] calcul |
| NACA 2415 (Wilga) | 1,52 (α 17°) | 6,53 | 0,0065 | [S] ; becs de la Wilga non modélisés |
| NACA 23018 (Do 27) | 1,54 (α 17°) | 6,15 | 0,0073 | [S] |
| NACA 23012 (**substitut** du 23013.5 des DR400) | 1,54 (α 15,8°) | 6,73 | 0,0059 | [S] ; **ce n'est pas le profil de la Régent**, juste le plus proche disponible |
| NACA 63A416 (Rallye) | **absent** (page de polaire non récupérée) | – | – | |
| NACA 43013.5 / 23013.5 modifié (DR400/180R / Régent) | **absent** | – | – | |

La seule affirmation **mesurée** et sourcée sur la pente de portance est celle du rapport NACA 824 (S12 p. 30) : pour les profils minces de 6 à 10 % d'épaisseur des familles à 4 et 5 chiffres et de la série 64, la pente est très proche de 2π par radian, soit **0,110 par degré**. Elle ne vaut pas pour des profils de 15-18 % d'épaisseur comme le 63A416 ou le 23018. Les CLmax mesurés du rapport 824 ne sont que sur des graphiques (figures 39 et suivantes) : **aucune valeur [G] n'a été relevée**.

## 5. Ce qui permet déjà de bâtir un modèle 6 ddl avec volets

### 5.1 Coefficients de portance maximale par déduction [D]

CL = 2 m g / (ρ V² S), ρ = 1,225 kg/m³, V la vitesse indiquée prise égale à la vraie (au niveau de la mer), m la masse du manuel. **Hypothèse non vérifiée** : la vitesse de décrochage publiée est une vitesse indiquée (IAS) à l'erreur d'installation près, et la masse est celle du tableau.

| Remorqueur et configuration | Données [C] | CLmax déduit |
|---|---|---|
| DR400/180 Régent, volets rentrés | 1 100 kg, 14,2 m², 105 km/h, ralenti | **1,46** |
| DR400/180 Régent, cran de décollage | 99 km/h | **1,64** |
| DR400/180 Régent, cran d'atterrissage | 95 km/h | **1,78** |
| DR400/180 Régent, remorquage « premier cran » | 760 / 850 / 1 000 kg à 87 / 92 / 100 km/h | **1,47 / 1,47 / 1,46** (cohérent entre les trois masses) |
| Super Cub 150, volets 50° | 794 kg, 16,58 m², 43 mph | **2,07** |
| Super Cub 150, volets rentrés | 47 mph (« environ 4 mph de plus ») | **1,74** (approximatif) |
| Pawnee D 235, volets sortis | 1 315 kg, 17,0 m², 61 mph | **1,67** |
| Husky A-1C-180, volets, moteur réduit | 998 à 1 021 kg, 17,0 m², 53 mph | **1,67 à 1,71** |
| Husky A-1C-180, volets, **moteur en marche** | 43 mph | **2,5 à 2,6** |

Trois enseignements.

1. Le gain de CLmax dû aux volets est **modeste** : +0,18 (15°) à +0,32 (60°) sur la Régent, environ +0,33 pour 50° sur le Super Cub. Cohérent avec des volets étroits (≈ 10 % de corde sur la Régent, valeur [D]).
2. **Le souffle de l'hélice change tout** : sur le Husky, le CLmax *effectif* passe de 1,67 à ≈ 2,5 entre moteur réduit et moteur en marche (+0,9). Un remorqueur tracte à plein gaz : la portance maximale « utile » est celle du moteur en marche, et **aucun manuel lu ne la donne** pour les autres types.
3. **Un point d'incohérence à lever** : dans le tableau de remorquage de la Régent, le décrochage « avec le premier cran » (CL 1,47) coïncide avec celui des **volets rentrés** du tableau 5.02 (1,46), pas avec le cran de décollage (1,64). Soit l'étiquette est inexacte, soit les conditions (moteur) diffèrent. On ne tranche pas.

La constante `1,9` utilisée par `TugAi::lift_off_speed` (« CL max 1,9, volets de décollage », commentée *estimation*) est **plus haute** que tout ce qui a pu être déduit pour un cran de décollage (1,64 pour la Régent) ; elle est du même ordre que le Super Cub plein volets (2,07), mais ce n'est pas un cran de décollage. Elle n'est confirmée pour aucun type.

### 5.2 Modèle de portance par cran de volet

Possible dès maintenant, **avec les hypothèses suivantes, toutes non vérifiées** :

- **Portance linéaire jusqu'à saturation** : `CL = CLα · (α − α₀(δ))`, plafonnée à `CLmax(δ)`, avec `δ` le cran. `CLmax(δ)` se déduit des Vs publiées (tableau ci-dessus) et ne vaut qu'à la masse et au moteur du manuel.
- **Pente tridimensionnelle** : pente 2D du profil (6,2 à 6,7 par rad, S13, ou 2π de S12) corrigée de l'allongement `A = b²/S` (valeurs [D] : Commodore 7,5-7,7 ; Wilga 7,9 ; Pawnee 7,1 ; Super Cub 7,0 ; Husky 6,9 ; DR400/180R 5,6 ; Régent 5,35) par la formule de la ligne portante `a = a₀ / (1 + a₀ / (π A e))`, avec un facteur d'Oswald **e = 0,9 supposé**. À titre d'ordre de grandeur : DR400/180R, a ≈ 4,5 par rad. **Hypothèse, pas une donnée.**
- **Angle de portance nulle `α₀(δ)`** : aucune source. On peut le prendre égal à celui du profil plus un incrément proportionnel à `δ` calé pour retrouver `CLmax(δ)` ; c'est un recalage, pas une mesure.
- **Cran et angle** : à retenir sourcés seulement pour la **180R (15° et 60°)**, le **Super Cub (0° et 50°, trois positions)**, la **Wilga (max 44°)**, le **Pawnee (max 57°)**, le **Commodore (max 30°)**. Les angles intermédiaires et le nombre de crans manquent ailleurs.
- **Traînée** : sans CD0 ni polaire d'avion, on peut seulement recaler un `CD0` et un `e` sur la puissance et la vitesse (le catalogue le fait déjà à partir de la montée publiée) ; l'ajout de traînée de volets n'a **aucune** source.
- **Souffle d'hélice** : à modéliser par une augmentation de `CLmax` en fonction de la poussée, d'après l'ordre de grandeur du Husky (+0,9) : **hypothèse non vérifiée sur les autres types**.
- **Becs de la Wilga** : CLmax plus élevé, pente inchangée au premier ordre ; non chiffré.

### 5.3 Données de validation du remorquage

À utiliser comme **cibles de test** (pas comme entrées) : montée du DR400/180 Régent à 760 kg (7,2 m/s seul ; 2,75 m/s avec un planeur, FAR 23.65b), masses et vitesses de remorquage du Commodore (S1 Note 5) et de la Régent (S3 p. 7.16-7.17), vitesse optimale de montée du Commodore (110-115 km/h volets rentrés). Le chiffre « 3,85 m/s » du Commodore 180 (Wikipédia) est une montée libre à la masse max, **pas une montée en remorquage**.

## 6. Ce qui manque et qui est réellement bloquant

### 6.1 Bloquant pour un modèle 6 ddl crédible

| Manque | Pourquoi bloquant | Pour tous les types |
|---|---|---|
| **Coefficients de moment** : `Cm0`, `Cmα` (marge statique), `Cmδe` (efficacité de profondeur), `Cmδf` (cabrage ou piqué dû aux volets), `Cmq` | Sans eux, ni le trim par vitesse, ni l'effet des volets en tangage, ni la tenue de pente du remorqueur ne sont modélisables. | absents |
| **Efficacité des gouvernes en roulis et lacet** : `Clδa`, `Cnδr`, dérivées `Clβ`, `Cnβ`, `Clp`, `Cnr` | Le remorqueur à 6 ddl doit virer et dériver sous traction du câble. | absents |
| **Moments d'inertie** `Ixx`, `Iyy`, `Izz`, `Ixz` et **position du centre de gravité réelle** | Dynamique de rotation. Les TCDS donnent les limites de centrage par rapport à un repère (non extraites ici) ; les inerties ne sont dans aucune source ouverte. | absents |
| **CLmax moteur en marche** par cran | Le remorqueur vole à plein gaz (§5.1, souffle d'hélice). | un seul indice, le Husky |
| **CD0 et polaire de traînée par cran**, rendement d'hélice, courbes de puissance en altitude | Bilan de puissance réel au lieu du recalage sur une montée de Wikipédia. | absents (les courbes d'hélice et abaques de montée des manuels ne sont pas dans les extraits lus) |
| **Géométrie de l'empennage et bras de levier** | Volume d'empennage, donc `Cmα` par calcul. Seule la Régent a les surfaces (S3 p. 1.04) ; les bras manquent. | absents |
| **Comportement après décrochage** | Un remorqueur peut décrocher en montée remorquée ; aucune source. | absents |

### 6.2 Bloquant pour le catalogue

- **Do 27A** : aucune donnée primaire (§3.7) ; ses chiffres de décrochage sont inutilisables.
- **Commodore 150, DR400/180R, Wilga 35A** : décrochage, Vy et taux de montée absents ; **manuels de vol non obtenus** (un MS 893E en français existe sur beligneux.net et Scribd, non téléchargeable ici ; le manuel DR400 série avec son supplément 180R existe sur ManualMachine, qui a répondu 403, et sur ManualsLib, non tenté).
- **Husky** : conflit de masse max (998 kg à la TCDS contre 1 021 kg pour le constructeur) ; crans de volets absents.
- **Masse de remorquage du Commodore** : 780 kg (MS 893) et 760 kg (MS 892) à la TCDS, contre 1 050 et 980 kg de masse max ; le catalogue du simulateur n'en tient pas compte.

### 6.3 Comment y remédier

1. **Manuels de vol complets** : demander au club (Corbas) les AFM des remorqueurs réellement utilisés (Q5 de la BIBLE), à défaut au constructeur : Daher pour le Rallye, Robin Aircraft pour la 180R, Aviat, PZL/Airbus Poland. Un AFM contient les vitesses de décrochage par cran, les Vy et les abaques de montée. Il faut les **relire sur le document**, pas sur un résumé.
2. **Essais en vol instrumentés**, avec un enregistreur GNSS + centrale inertielle + positions de gouvernes (potentiomètres ou lecture vidéo) sur le remorqueur du club, atelier de quelques vols :
   - décrochages **par cran et à gaz réduits / à plein gaz** avec masse pesée : donnent `CLmax(δ)` réel ;
   - **courbe de trim** (angle de profondeur ou effort en fonction de la vitesse, par cran) : donne `Cmδe / Cmα` et l'effet de moment des volets ;
   - **doublets** de profondeur, de direction, d'ailerons : identification de `Cmq`, `Clp`, `Cnβ` par moindres carrés ;
   - **montées à vitesse constante avec et sans planeur**, avec la traction du câble mesurée (dynamomètre sur le crochet) : bilan de puissance et traînée du couple remorqueur-planeur.
3. **Calcul à partir de la géométrie** : pour les dérivées de stabilité, les outils publics (AVL, XFLR5, OpenVSP, DATCOM) donnent un premier jeu **calculé** (statut [S], à ne jamais présenter comme mesuré) à recaler sur les essais ci-dessus. La géométrie est à relever sur le remorqueur du club (plan trois vues, longueur de fuselage, positions de l'empennage), faute de plans publics.
4. **Pesée et centrage** du remorqueur du club (masse à vide, centre de gravité, inerties approchées par suspension bifilaire ou méthode du pendule, ou calcul de masses ponctuelles).
5. **Polaires mesurées** : relever les courbes de CLmax et de CD des profils sur les figures de S12 (NACA 23012, 2415, 23018) et dans les rapports UIUC de profils à bas Reynolds, **en notant que c'est lu sur graphique [G]**.

## 7. Limites de cette note

- 16 grandeurs retenues sur 8 remorqueurs : **75,0 % des cases sont renseignées (96 sur 128), dont 48,4 % par une source primaire (62 sur 128)**. Les 32 cases absentes sont listées ci-dessus.
- Aucune valeur n'a été lue sur un graphique : les abaques de performance, courbes d'hélice et polaires mesurées sont les grands absents.
- Les valeurs du Pawnee (brochure) viennent d'une lecture par outil de résumé : à relire. Les copies FAA hébergées par un tiers sont à confirmer dans le DRS.
- Le DR400/180 documenté (Régent) n'est **pas** la 180R (surface 14,2 contre 13,6 m², masse max 1 100 contre 1 000 kg, hélices et probablement profil différents) : ses courbes ne s'appliquent qu'à titre d'ordre de grandeur.
- Les vitesses sont en IAS sauf mention ; le simulateur manipule des vitesses vraies : la conversion à l'altitude du terrain d'essai reste à faire.
