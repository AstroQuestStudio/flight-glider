# 23 — Vrille : références de planeurs (monoplaces d'abord), loi d'échelle et CD90

*Rédigé le 01/12/2026. Recherche web seule : aucun code lu ni modifié, aucune compilation. Suite de `14-vrille.md` (§ 8 à § 8 quinquies).
Chaque chiffre porte une étiquette : **cité** (copié d'une source, avec lien, page du PDF et citation), **calculé** (par moi, formule
donnée) ou **absent** (cherché, non trouvé). Les numéros de page sont ceux du **fichier PDF** (pas de la pagination imprimée), sauf mention.
Les PDF n'ont pas été versionnés ; seules les URL sont citées.*

## 0. Résumé

- **Six points chiffrés** de « perte de hauteur par tour » ont été trouvés (Blanik L-23 solo et en double, ASK 21, Standard Astir III,
  Twin Astir, KR-03A Puchatek), plus deux sources génériques. **Un seul est un monoplace** (Standard Astir III, 15 m). **Aucun planeur de plus de
  17,5 m d'envergure** n'a de perte par tour publiée dans ce que j'ai pu lire ; **aucun monoplace de 18 à 21 m** non plus.
  Les manuels modernes de monoplaces lus (ASW 20 L, Discus CS, Ventus 2c) ne donnent **ni durée d'un tour ni perte par tour** : seulement
  la procédure de sortie, le nombre de tours avant la spirale ou la perte de hauteur *à la sortie*.
- **Loi d'échelle (perte par tour ∝ envergure)** : **ni confirmée ni infirmée**. Les envergures couvrent 15 à 17,5 m (rapport 1,17) alors que la
  dispersion à envergure égale est de 1,5 (Blanik : 79 m solo, 119 m en double, même planeur). Coefficient de corrélation perte/envergure
  r = 0,22 sur n = 6 (**calculé**) : aucun pouvoir de discrimination. Ramenées à 21 m par ce rapport (extrapolation de +20 % hors données),
  les six valeurs donnent **74 à 154 m, médiane 111 m** (**calculé**) : **les 122 m du modèle tombent dans cette enveloppe**.
- **CD90 d'une plaque d'allongement 33** : **absent** comme valeur lue directement chez Hoerner (livre non accessible). **Calculé** à partir de
  trois ajustements publiés de la figure 28 de Hoerner (cités dans ECN-RX--01-004) : **1,61 / 1,67 / 1,69**. Le 1,6 retenu au § 8 quater
  est cohérent. Si l'on traite chaque demi-aile comme une plaque d'allongement 16,5 (hypothèse de ma part) : 1,41 à 1,47.
- **Conséquence pour l'objectif** : la cible « ≤ 79 m » du test (a'''') compare un planeur de 21 m à des planeurs de 16 m ; à 21 m elle n'est
  appuyée par aucune donnée. Cibles possibles chiffrées au § 6 : le modèle est à 1,02 fois la valeur du Twin Astir ramenée à 21 m (120 m), à 1,30 fois celle du
  seul monoplace (Standard Astir III, 94 m), à 1,65 fois la plus basse (ASK 21, 74 m).

## 1. Ce qui n'a pas pu être lu (blocages, non contournés)

| Source | Intérêt | Résultat |
|---|---|---|
| USAF TPS, ASK 21 / TG-9 (`https://apps.dtic.mil/sti/tr/pdf/ADA213513.pdf`) | spin d'un planeur, mesures | **403** (curl et WebFetch) |
| USAF 412 TW, DG-1000S (`https://apps.dtic.mil/sti/trecms/pdf/AD1143409.pdf`) ; ADA626043 ; ADA427426 | spins mesurés d'un planeur de 20 m | **403** ou page anti-robot ; **non lus** |
| BGA / gliding.co.uk : fiches des ASW 19, ASW 27, Discus, LS4, Standard Cirrus, Ventus 2, Janus, etc. (`gliding.co.uk/wp-content/uploads/sites/3/2015/04/…`, `…/2019/07/Spinning.pdf`) | manuels de monoplaces | **403** (curl et WebFetch) ; **non lus** |
| Manuel JS1 (21 m) `https://swiss-sailplane.ch/wp-content/uploads/2020/05/JS1-Flight-Manual-Issue-4.pdf` | **monoplace de 21 m**, la meilleure cible | **403** ; **non lu** (un moteur de recherche cite « 100 à 150 m de perte à la sortie » : **non vérifié**, non utilisé) |
| manualshive.com (Ventus 2c) | manuel | page « Anubis » anti-robot, non contournée |
| manuel Junior SZD-51-1 (`shobdongliding.co.uk/pdf/JuniorFlightManual.pdf`) | monoplace 15 m | **404** |
| Scribd (Flughandbuch ASG 29 Es, Hoerner « Fluid-Dynamic Drag ») | monoplace 18 m, CD90 | contenu non fourni par la page : **non lu** |
| Princeton `maelabs/hpt/mechanics/mecha_54.htm` | table de traînée | **403** |

Pas d'article *Technical Soaring* ni de rapport OSTIV/SSA trouvé qui **mesure** une vrille de planeur (recherche faite ; un seul article lu,
`https://journals.sfu.ca/ts/index.php/ts/article/download/193/178` « Flight Test of Gliders and Powered Gliders » (R. Blume, vol. 30, 2006) : il décrit la
méthode d'essai de vrille, avec parachute de queue et lest largable, **sans aucun chiffre de perte par tour ni de taux de rotation**). Les NASA NTRS 19780005068 et 19720010362 portent sur des avions
(grand incidence, chasseurs) : écartés. Le rapport NASA 19780015138 (§ 3.5) est déjà écarté au § 8 de `14-vrille.md` (cotations de pilotes).
Mes premières requêtes `curl` portaient un en-tête `User-Agent` de navigateur générique ; les suivantes sont sans en-tête particulier ; la réponse était la même (403).

## 2. Tableau planeur × grandeur

Légende : « — » = **absent** de la source lue. Valeurs entre parenthèses = **calculées**. Les citations (§ 3) donnent la phrase exacte.

| Planeur | Places | Envergure b (m) | Surface S (m²) | Masse (kg) | Charge alaire (kg/m²) | Vitesse en vrille | Durée d'un tour | Perte par tour | Assiette | Tours pour la sortie |
|---|---|---|---|---|---|---|---|---|---|---|
| **Standard Astir III** (Grob G 102) | 1 | 15,0 | 12,4 | 380 ou 450 max | 30,6 / 36,3 max | entrée à 70 km/h (38 kt) ; vitesse de ressource ≈ 160 km/h | **5 s** | **220 ft = 67 m** | — | — |
| **ASK 21** (Schleicher) | 2 | 17 | 17,95 | 600 max | 33,4 max | 30 à 40 KIAS (56 à 74 km/h) | **2,5 s** (raide) à **4,5 s** (plate) ; 140 à 90 °/s | **200 ft = 60 m** (150 à 250 ft = 46 à 79 m) ; inversé 200 à 300 ft (61 à 91 m) | moyenne 40 à 50° vers le bas ; raide 70° ; plate jusqu'à l'horizon | fraction de tour (illisible) ; plus d'un tour supplémentaire aux CG arrière et fortes inerties |
| **Blanik L-23** | 2 | 16,2 | 19,15 | 420 (solo, 925 lb) ; 510 (double, 1 124 lb) | (21,9 solo ; 26,6 double) | — (décroche ≈ 32 KIAS selon `14` § 8 quinquies) | **3,5 s** | **260 ft = 79 m** solo ; **390 ft = 119 m** double | 60 à 70° vers le bas | — |
| **Twin Astir** (Grob G 103) | 2 | 17,5 | 17,8 | 650 max | 36,5 max | entrée à 80 km/h (43 kt) | **3 s** | « **about 100 m (300 ft.)** » (300 ft = 91 m : incohérence interne de la source) | — | — |
| **KR-03A Puchatek** | 2 | 16,4 (53,8 ft) | 19,4 (209,2 ft²) | 540 (1 190 lb) max | 27,8 (5,69 lb/ft²) max | — | — | **330 ft = 101 m** | « steep characteristic » | — |
| **Astir CS** (manuel « Jeans ») | 1 | — | — | 380 (836 lb) sans eau | — | ≈ 86 kt à la ressource | — | ≈ 220 ft **par rotation**, formulation ambiguë (hauteur perdue « pour revenir en vol normal » après un tour) | — | — |
| **Discus CS** | 1 | — (illisible) | — (illisible) | 525 max ; 350 pour la polaire | 33 (à 350 kg) | 140 km/h (ressource) | — | — ; perte **à la sortie** 50 à 80 m | — | « ½ tour environ après le début de la sortie » (CG arrière) |
| **ASW 20 L** (16,59 m / 15 m) | 1 | 16,59 ou 15 | — | 380 (16,59 m) ; 454 (15 m) max | 33 et 43 cités comme bases de table | — | — | — | ≈ 30° (CG arrière, début) | 5 à 7 tours avant la spirale (CG arrière) ; < 1 tour (CG avant) |
| **Ventus 2c** (15 m / 18 m) | 1 | 15,00 ou 18,00 | 9,67 ou 11,03 | 525 ou 600 max | (54,3 ; 54,4) | — | — | — | — | — |
| **Duo Discus** | 2 | 20,00 | 16,40 | 420 à 700 | 29,9 à 42,7 | — | — | — ; perte **à la sortie** jusqu'à ≈ 100 m | — | ¼ à ½ tour |
| **DG-1000S** | 2 | 20 (ou 18) | 17,53 (20 m) | 750 max | (42,8 à 20 m) | — | — | — ; perte à la sortie ≈ 100 m (320 ft) | — | spirale possible après 1 à 2 tours |
| **Grob G 103** (message de forum citant un manuel) | 2 | — | — | — | — | — | 3 s | ≈ 80 m | — | — |
| **ASH 31 Mi, modèle** (`14` § 8 quater) | 1 | 21 | 13,16 | 455 à 700 | 35 à 53 | 33,9 m/s | (3,76 s : 2π/1,67) | **≈ 122 m** | −49,9° | — |

Cases propres au modèle : issues de `14-vrille.md` ; les 3,76 s sont **calculés** (2π / 1,67 rad/s).

## 3. Citations par planeur (source, page du PDF, texte exact)

**Standard Astir III (Grob G 102)** — monoplace de 15 m, manuel de vol du constructeur, copie numérisée (OCR imparfait),
`https://www.aecaosta.it/wp-content/uploads/Grob102_-Flight_Manual-NON-era-sul-sito-questo.pdf`.
- p. 26 (« 3. Spins ») : « Reduce speed slowly to 70 km/h (38 kts): pull the stick back and give full rudder. The aircraft spins slowly at one turn every 5 seconds. The height loss is 220 ft. per turn. Recovery: Opposite rudder, pause, stick forward till rotation stops, recover gently at about 160 km/h (86 kts). » **cité**
- p. 4 (« Technical Data ») : « Wingspan 15,0 m (49,2 ft) » ; la surface est brouillée par l'OCR (« Wing area 1,26 m (…) » et « 12,4 m 2 (133,5 sq.ft.) ») ; p. 30 : « All up weight 380 (838) 450 (992) kg(lbs) / Wing loading 30,6 (6,3) 36,3 (7,4) kg/m2 ». **cité** ; S = 12,4 m² confirmée par le calcul 450 / 36,3 = 12,4 (**calculé**).
- p. 28 (§ IV.10 « Flight with water ballast ») : « The entry to the spin is more abrupt than without water ballast, but it will be recovered by the standard procedure immediately. » **cité**. Remarque : « 220 ft. per turn » ne précise pas la masse ni le centrage : **absent**.

**ASK 21 (biplace, Schleicher)** — annexe 2 de TN 4b « Spin-Parameters », `https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_US_HB.pdf` (PDF p. 21, annexe « Page 4 à 5 sur 9 ») ; données : manuel ASK 21 B du club DDSC, `https://ddsc.org.au/wp-content/uploads/2023/06/ASK-21B-Flight-Manual-2023-6-9.pdf`, p. 12.
- « The rotation rate of the spin is as fast as 140 degrees per second, or one turn every 2.5 seconds. […] During the flat phase, the rotation rate is as slow as 90 degrees per second or one turn every 4.5 seconds. » **cité**
- « In all spins, the altitude loss is approximately 200 feet [60 m] per turn with a variance of 150 feet [46 m] minimum to 250 feet [79 m] maximum. » **cité**
- « The pitch attitude during ASK 21 upright spins averages 40 to 50 degrees nose low. The steep phase of the oscillation is as much as 70 degrees nose low and the flat phase as high as the horizon. In no case does the flat phase tend toward an unrecoverable situation. » **cité**
- « In most cases, airspeed oscillates between 30 and 40 KIAS [56 and 74 km/h] ». **cité**
- Inversé : « Altitude loss is 200 to 300 feet per turn [61 to 91 m] and rotation rate is one turn every 3 to 2½ seconds. » **cité**
- Sortie : « When opposite rudder is initiated at a slow point or flat phase of the spin, the rotation stops in [fractions de tour illisibles dans l'extraction] turn and the aircraft recovers. » ; aux CG de 14 à 16 pouces [355 à 406 mm] et fortes inerties, « recovery can take up to 1[fraction illisible] additional turns ». **cité, fractions de tour illisibles : nombre exact de tours = absent**
- Données (ddsc, p. 12) : « Span 17 m », « Wing area 17.95 m2 », « Aspect ratio 16.1 », « Max. Take-Off Mass 600 kg », « Max. Wing loading 33.4 kg/m2 ». **cité**. La masse pendant les essais de vrille n'est pas donnée : **absent**.

**Blanik L-23** — `http://www.franconiasoaring.org/pdf-files/Flight_Manual_Blanik_L23.pdf`.
- p. 45 (§ 4.4.6 « Spin ») : « The attitude during the spin is 60' to 70' nose down and the loss of height in one turn is aproximately 260 ft when flying solo and 390 ft when flying dual. The time of one revolution of the spin is approximately 3.5 secs. » **cité** (fautes d'origine conservées)
- p. 8 : « Wing span 53.15 ft (16.2 m) », « Wing area 206.13 sq ft (19.15 sq.m) » (avec extensions : 18,2 m, 20,00 m²). p. 13 : « Maximum take-off and landing weight: with two occupants 1124 lb ; with one pilot 925 lb ». **cité**. Charges alaires 21,9 et 26,6 kg/m² : **calculées** (420 / 19,15 et 510 / 19,15).

**Twin Astir (Grob G 103)** — manuel de vol, `https://txwg.cap.gov/media/cms/TwinAstirFHRev9_2EF88B5CF6E02.pdf`.
- p. 25 : « 3. Spin (possible in aft c.G. positions only) Preparation. Decrease speed slowly to 80 km/h (43 kts, 50 mph) pull stick back and give full rudder. Glider spins slowly. Rotation rate is one turn every 3 seconds with a height loss of about 100 m (300 ft.) per turn. » **cité**
- p. 8 : « Span 17.5 m », « Wing Area 17.8 m2 », « Maximum Flying Weight 650 kg (1435 lbs) », « Maximum Wing Loading 36.5 kg/m2 ». **cité**

**KR-03A Puchatek** — `https://www.cypresssoaring.org/Resources/Club%20Documents/Krosno%20POH.pdf`.
- p. 39 (§ 3.5) : « The spinning of KR-03A sailplane is of steep characteristic and the recovery is easy and quick. […] The height loss in spinning ranges about 330 feet for one turn and in recovery up to 330 feet. » **cité**
- p. 15 : « Span 53.8 ft », « Wing area 209.2 sqft », « Maximum all-up mass 1190 lbs », « Maximum wing loading 5.69 lbs/ft2 ». **cité**. Durée d'un tour : **absent**.

**Astir CS (manuel scanné « Jeans »)** — `https://ddsc.org.au/wp-content/uploads/2021/10/Astir-Jeans-Flight-Manual.pdf` (OCR très dégradé). « Height lost per rotation is approximately 220 ft. The speed reached when levelling out is about 86 kts. » et « The height lost in returning to the normal flying position after a single-rotation spin, is about 220 ft. » (**cité** ; le second énoncé suggère une perte de sortie, pas une perte par tour en régime établi : **ambigu**, non utilisé dans les calculs). Envergure et surface : **absent** (non lisibles).

**Discus CS** — manuel (juin 1990, copie `https://pngc.co.uk/wp-content/uploads/2024/02/Discus-Flight-Manual-6.pdf`, OCR dégradé).
- p. 51 : « Following the standard recovery procedure the loss of height during recovery from a spin is approximately 50 to 80 m (164 to 262 ft) measured from the point at which recovery is initiated to the point at which horizontal flight is regained. Unfavourable (steep) attitudes on recovery might even cause a loss of height of up to […] (492 ft). » (chiffre en mètres illisible ; 492 ft = 150 m **calculé**). « Recovery speed is between about 120 and 190 km/h ». « with the C.G. at the fully forward position spins cannot be induced ». **cité**
- p. 62 : « Spins are only possible when the C.G. position is aft. […] If spun with the C.G. at the fully aft position, the spin will continue for approximately half a turn after recovery action is initiated. » **cité**
- p. 70 : « wing loading 33 kg/m2 » pour « an all-up weight of 350 kg » ; masse maximale 525 kg. **cité** (350 / 33 = 10,6 m², **calculé** ; envergure et surface **absentes** du texte lisible).

**ASW 20 L** — manuel, transcription HTML `https://www.schellenberg.nl/frank/Tools/Gliding/PH1586/Manuals/ASW20L%20-%20Flight%20And%20Operations%20Manual.html` (pages du manuel imprimé).
- p. 29-30 : « At forward C. of G, positions the ASW 20 L spins very steeply and starts spiraldive after less than one turn, whereas at rear C. of G. positions the gliders pitch becomes steeper and steeper after an initial flat and slow turn ( approx. 30 negative pitch ) until the transition into spiral dive develops after 5 to 7 turns. » **cité**
- p. 25 : « Extending the airbrakes ( spoilers ) slows down rotation speed, but needs more height for recovery ». p. 29 : « the ASW 20 L spins easier and flatter with positive ( down ) flap settings ( 4 + 5 ) than with negative ( up ) flap settings ( 2 + 1 ) ». **cité**
- p. 19 : « Span : 16,59 m 15 m », « Empty weight with min. equipment 260 … 255 », « Max. all up weight 380 … 454 ». **cité**. Surface : **absent**. Durée d'un tour, perte par tour, vitesse en vrille : **absent**.

**Ventus 2c (15 / 18 m)** — manuel Schempp-Hirth, page `https://www.manualslib.com/manual/2499400/Flugzeugbau-Ventus-2c.html` (lue par extraction de la page web, PDF non téléchargé) : p. 41 « Hold aileron neutral. Apply opposite rudder (i.e. against the direction of rotation of the spin). Ease control stick forward until rotation ceases and the airflow is restored. » ; p. 18 : envergure 15,00 m / 18,00 m, surface 9,67 m² / 11,03 m² ; p. 26 : masse maximale 525 kg / 600 kg. **cité** (via l'outil de lecture, à reconfirmer sur le PDF). Charges alaires 54,3 et 54,4 kg/m² **calculées** (525 / 9,67 ; 600 / 11,03). Aucune perte par tour ni durée de tour : **absent**.

**Duo Discus (20 m, biplace)** — `https://pngc.co.uk/wp-content/uploads/2024/02/DuoDiscus-Flight-Manual-6.pdf` (OCR dégradé). p. 24 : « Span 20.00 m », « Area 16.40 m2 », « Aspect ratio 24.4 », masses « 420 kg » (à vide, approx.) et « 700 kg » (max), « Wing loading 29.9 - 42.7 kg/m2 ». p. 46 : « the sailplane will stop rotating after about 1/4 to 1/2 turn. The loss of height - from the point at which recovery is initiated to the point at which horizontal flight is first regained - can be up to about 100 m (328 ft) ». **cité**. C'est une perte **à la sortie**, pas par tour : durée de tour et perte par tour **absentes**.

**DG-1000S (20 m, biplace)** — manuel de vol, `https://zweefvliegopleiding.nl/images/pegase/flugh-1000s-e.pdf`, p. 15 : « With medium and forward C.G. positions prolonged spinning is not possible. The DG-1000S will terminate the spin by itself after a certain number of turns dependent on the C.G. position. […] In addition there is a tendency that the spin will turn into a spiral dive after 1 or 2 turns. », « Height loss during recovery is approx. 100 m (320 ft) ». Tableau technique (colonnes 18 m / 20 m mélangées par l'extraction) : envergure 20 m, surface 17,53 m², masse maximale 750 kg. **cité** ; charge 42,8 kg/m² à 20 m : **calculée** (750 / 17,53), sous réserve de la lecture des colonnes. Le rapport d'essais USAF sur ce planeur : **non lu** (403).

**Sources génériques** (pas un type précis) :
- Gliding Australia, `https://doc.glidingaustralia.org/index.php?Itemid=101&alias=2576-2019-is-incipient-spin-training-permitted-in-your-aircraft&category_slug=operations-advice-notices&option=com_docman&view=download`, p. 3 : « Descent rates during a stable spin in gliders are typically between 300 to 800 feet per rotation (a rotation could take as little as 2½ seconds), depending on type. » **cité** (91 à 244 m, **calculé**). Aucun type, aucune mesure.
- Kai Gertsen, « Spinning », `http://flsc.org/portals/12/PDF/Spinning.pdf`, p. 4 (« Height loss ») : « The rate of descend once the spin is fully developed is about 100 feet per second or 70 MPH. In a modern two-seater trainer the rate of rotation is in the order of 4 seconds per revolution. » et « After 360° of rotation total height loss will be in the order of 550ft. Two revolutions will use up about 750ft. » **cité** (article d'instructeur, planeur non désigné, aucune mesure citée). **Calculé** : 100 ft/s × 4 s = 400 ft = 122 m par tour ; (750 − 550) ft = 61 m par tour supplémentaire. Source de statut faible, **non utilisée dans les tests du § 4**.

## 4. (a) Test de la loi d'échelle

**Loi supposée** (`14` § 8 quinquies, hypothèse non vérifiée) : taux de chute ∝ V, rotation Ω ∝ V/b, donc perte par tour = vz × 2π/Ω ∝ b, indépendante de V.

**Points exploitables** (perte par tour **citée** avec b et S **cités** ; rapport L/b et valeur à 21 m **calculés**, L à 21 m = L × 21 / b) :

| Point | b (m) | S (m²) | Charge (kg/m²) | Perte L (m) | L / b | L à 21 m (m) | Vitesse verticale L/T |
|---|---|---|---|---|---|---|---|
| S — Standard Astir III (monoplace) | 15,0 | 12,4 | 30,6 à 36,3 | 67 | 4,47 | 94 | 13,4 m/s |
| K — ASK 21 | 17,0 | 17,95 | ≤ 33,4 | 60 (46 à 79) | 3,53 | 74 (57 à 98) | 13 à 24 m/s (`14`) |
| A — Blanik solo | 16,2 | 19,15 | 21,9 | 79 | 4,89 | 103 | 22,6 m/s |
| B — Blanik double | 16,2 | 19,15 | 26,6 | 119 | 7,34 | 154 | 34,0 m/s |
| T — Twin Astir | 17,5 | 17,8 | ≤ 36,5 | 100 (91 si l'on prend « 300 ft ») | 5,71 (5,22) | 120 (110) | 33,3 m/s (30,5) |
| P — KR-03A Puchatek | 16,4 | 19,43 | ≤ 27,8 | 101 | 6,13 | 129 | — |
| **M — modèle ASH 31** | **21,0** | 13,16 | 35 à 53 | **122** | 5,81 | 122 | 32,5 m/s |

Perte par tour en fonction de l'envergure (lettres du tableau ; une ligne = 10 m de perte, une colonne = 0,25 m d'envergure) :

```
 160 |
 150 |
 140 |
 130 |
 120 |         B                  M
 110 |
 100 |          P   T
  90 |
  80 |         A
  70 |    S
  60 |            K
  50 |
  40 |
     +---------------------------------
      14  15  16  17  18  19  20  21  22   envergure b (m)
```

**Résultats chiffrés (calculés, n = 6 points de planeurs, le modèle exclu)** :
- Corrélation perte / envergure **r = 0,22** ; pente log-log perte contre b = **1,16** (loi : 1), mais **1,47** si l'on retire le Blanik double (r = 0,40) : la pente n'est pas stable. L'intervalle d'envergure est 15 à 17,5 m, soit un rapport de 1,17, **inférieur à la dispersion à envergure égale** (79 contre 119 m à 16,2 m : rapport 1,50) : ce jeu de données **ne peut pas distinguer** « ∝ b » de « indépendant de b ».
- Corrélation (perte / b) contre charge alaire **r = −0,36** : aucun appui à l'idée que la charge alaire plus forte augmente la perte (le signe est même opposé), mais là encore n = 6 et les charges citées sont des **maxima** autorisés, pas les masses d'essai.
- Seul couple à masse variable pour un même planeur : Blanik solo/double, masse × 1,22 (1 124 / 925), perte × 1,50 (390 / 260). Un exposant de 2,1 (**calculé** : ln 1,50 / ln 1,215) alors que « ∝ V » ne donnerait que 0,5 (√m) : **la perte par tour dépend de la masse et du centrage bien plus que par la vitesse seule** (n = 1 couple ; le centrage n'est pas donné).
- Valeurs à 21 m par la loi : **74, 94, 103, 120, 129, 154 m ; médiane 111 m, moyenne 112 m** (**calculé**). Ce sont des **extrapolations de +20 à +40 % d'envergure**, présentées comme indicatives et non comme données.
- Vitesse verticale : les références donnent **13 à 34 m/s** (Astir III 13,4 ; Blanik 22,6 à 34,0 ; Twin Astir 30,5 à 33,3 ; ASK 21 13 à 24). Le modèle (32,5 m/s) est dans le haut de la fourchette ; **le seul monoplace (Astir III) tombe 2,4 fois moins vite** (13,4 contre 32,5 m/s) à charge alaire comparable (30,6 à 36,3 contre 35 à 53, soit un facteur √ de 0,76 à 1,0 seulement). Ce planeur tourne aussi plus lentement (5 s contre 3,76 s pour le modèle) : c'est le **modèle qui tombe vite**, pas seulement qui est grand.

**Verdict.** La loi d'échelle « perte par tour ∝ envergure » **n'est ni confirmée ni infirmée** : elle est compatible avec les points (la valeur du modèle ramenée à son envergure, 5,8 m par mètre d'envergure, se situe entre les rapports observés de 3,5 et 7,3), mais l'étroitesse du domaine d'envergure et la dispersion à envergure égale empêchent tout test. Elle **ne remplace pas** une vraie mesure à 18 à 21 m, qui manque. Que le modèle soit dans l'enveloppe ne prouve pas qu'il soit juste : il l'est par rapport à des **biplaces lourdement chargés** (Twin Astir, Blanik double) et **au-dessus** du seul monoplace.

## 5. (b) CD90 d'une plaque plane en fonction de l'allongement

- **Valeur de Hoerner pour AR = 33 : absent.** Le livre (*Fluid-Dynamic Drag*, 1965, p. 3-16 fig. 28) n'est pas accessible ; aucune copie lisible trouvée.
- **Source citée mais indirecte** : C. Lindenburg, *Stall coefficients. Aerodynamic airfoil coefficients at large angles of attack*, ECN-RX--01-004 (janvier 2001), `https://publicaties.ecn.nl/PdfFetch.aspx?nr=ECN-RX--01-004`, § « Influence of aspect ratio » : « In Hoerner "Fluid Dynamic DRAG" [6, p.3-16, fig.28] the drag coefficient is given as a function of aspect ratio AR. This is fitted by several authors » ; § 2.1.2 : « Hoerner gives for the drag of a plate […] = 1.98 » (allongement infini). Légende de la figure 4 (formules lisibles) : « Montgomerie: 1.98 − 0.81·(1 − exp(−20/AR)) » ; « Hibbs and Radkey: 1.98 − 0.81·tanh(12.22/AR) » ; « StC: 2.0 − 0.82·(1 − exp(−17/AR)) » ; « Viterna: 1.11 + 0.18·AR » (**coquille manifeste** : 0,18 × 33 = 6, absurde ; la forme usuelle est 1,11 + 0,018·AR, que je n'ai pas pu relire dans la source).
- **Calculé** (formules ci-dessus) :

| AR | Montgomerie | Hibbs et Radkey | StC | Viterna (0,018·AR, coefficient non relu) |
|---|---|---|---|---|
| **33** (aile entière de l'ASH 31) | **1,61** | **1,69** | **1,67** | 1,70 |
| 16,5 (si chaque demi-aile est une plaque ; **hypothèse de ma part**) | 1,41 | 1,47 | 1,47 | 1,41 |

- **Lecture** : pour AR = 33, **CD90 ≈ 1,6 à 1,7** (**calculé** à partir d'ajustements publiés du graphique de Hoerner ; ce n'est pas une valeur lue sur ce graphique). Le **1,6 retenu** au § 8 quater de `14` est dans cette plage (bas de la plage). Pour une demi-aile traitée seule, 1,4 à 1,5. Ce sont des plaques rectangulaires : l'arrondi du bord d'attaque, le vrillage et l'interaction des demi-ailes ne sont pas pris en compte (ECN note que la traînée à 90° est réduite par ces effets, et c'est un document d'éoliennes, pas de planeurs).
- Effet sur la perte par tour (balayage du modèle, `14` § 8 quater, **cité de ce document**) : CD90 1,4 → 114 m ; 1,7 → 125 m ; 2,0 → 133 m. Sur la plage sourcée 1,4 à 1,7, la perte par tour varie de 114 à 125 m (**± 5 %**) : **le CD90 n'est pas le levier** qui ramènerait 122 m vers 79 ou 94 m.

## 6. (c) Ce que cela change pour l'objectif « perte par tour ≤ cible »

Le test (a'''') exige aujourd'hui **≤ 79 m**, valeur du Blanik solo à 16,2 m (non mise à l'échelle). Cibles possibles et écarts du modèle (122 m), **calculés** :

| Cible (m) | Origine | Modèle / cible | Réduction nécessaire |
|---|---|---|---|
| 79 | Blanik solo, 16,2 m, non mis à l'échelle (cible actuelle) | 1,54 | −35 % |
| 74 | ASK 21 ramené à 21 m (la plus basse) | 1,65 | −39 % |
| 94 | seul monoplace (Standard Astir III) ramené à 21 m | 1,30 | −23 % |
| 111 | médiane des 6 valeurs ramenées à 21 m | 1,10 | −9 % |
| 120 | Twin Astir (le plus chargé des biplaces) ramené à 21 m | 1,02 | −2 % |
| 154 | maximum (Blanik double) | 0,79 | aucune |

Conséquences, en chiffres :
1. **La cible de 79 m n'est pas justifiée à 21 m** : elle compare un planeur de 16,2 m et 22 kg/m² à un planeur de 21 m ; ramenée à 21 m par la loi (elle-même non testée), la plus faible référence est 74 m et la plus forte 154 m. L'écart « 1,5 à 2,2 fois » de `14` § 8 ter était donc surestimé ; il est de **0,8 à 1,65 fois** selon la référence, avec **1,10 fois la médiane**.
2. **Le modèle n'est pas hors de l'enveloppe** des références disponibles (122 m dans 74 à 154 m), mais **il reste 1,3 fois au-dessus du seul monoplace** (94 m) et **tombe 2,4 fois plus vite** que lui (32,5 contre 13,4 m/s). Si l'objectif du simulateur est un monoplace de classe Standard/Club, la cible pertinente serait plutôt ≈ 95 m (−23 %) ; si c'est un planeur lourdement chargé à 21 m, 120 m est déjà atteint. **Je ne tranche pas** : aucun des deux n'est une mesure de l'ASH 31 (vrille interdite).
3. **Le CD90 est réglé** (1,6 sourcé à 1,6-1,7) mais **ne ferme pas l'écart au monoplace** : ± 5 % de perte sur la plage sourcée contre −23 % nécessaires pour 94 m. Une autre cause est à chercher (assiette de −50° contre la vrille « lente et plate » de l'Astir, portance de l'aile intérieure, traînée du fuselage, inerties ; `14` § 8 quater).
4. **Hors des données** : aucune référence à 18 à 21 m ; toutes les mises à l'échelle à 21 m sont des extrapolations de +20 à +40 % d'envergure. Ne pas les citer comme des mesures.

## 7. Limites et suite

- **Nature des valeurs** : ce sont des chiffres **de manuels de vol** (« approximately », « about »), probablement issus d'essais du constructeur, pas des mesures relues ; masse, centrage et incidences d'essai ne sont généralement pas donnés. n = 6 points, dont 2 pour un seul planeur.
- **OCR** : Discus CS, Duo Discus, Astir CS et Standard Astir III (surface) viennent de numérisations dégradées ; les chiffres cités ont été recoupés (Astir III : 450 / 36,3 = 12,4 ; Duo Discus : 700 / 16,4 = 42,7 comme imprimé), pas les phrases entières.
- **Manques à combler en priorité** (les 403 ci-dessus) : le rapport USAF TPS sur le DG-1000S (20 m, spins mesurés), l'ASK 21 / TG-9 (ADA213513), les manuels JS1 (21 m monoplace), ASG 29, Ventus 2/3, ASW 27/28. **Déblocage** : téléchargement manuel dans un navigateur par une personne, puis lecture des tableaux de vrille ; ou une trace de vol (IGC/enregistreur) d'une vrille d'un monoplace de 18 à 21 m.
- Aucun code, aucun test, README.md non modifiés.
