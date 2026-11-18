# Cockpit réel, retour d'efforts et fidélité de l'Avialsa A60 Fauconnet (2026)

*Synthèse réalisée le 18/11/2026 en appui à [00-BRIEF-PROJET.md](file:///C:/Users/trufa/Documents/flight-glider/docs/00-BRIEF-PROJET.md) et aux sources A60 ([plans/simulateur](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-plans-et-simulateur.md), [archives](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-recherche-plans-archives.md)). Conventions : **[Fait]** (donnée sourcée avec lien et date), **[Estimation]** (ordre de grandeur calculé ou fourchette marché), **[Hypothèse]** (choix d'architecture proposé).*

---

## 1. Cockpits et simulateurs de planeur existants (clubs et DIY)

* **[Fait]** **Simulateurs de clubs sur fuselages réels** : au Royaume-Uni, le [Booker Gliding Club (initiative août 2013, consulté 18/11/2026)](https://bookergliding.co.uk/gliding-simulator/) exploite une cellule biplace **K13** sous **Condor** avec doubles commandes à retour d'efforts, instrumentation complète avant/arrière et **3 écrans panoramiques** (préférés à la VR en instruction pour que l'instructeur voie le regard de l'élève). Le [Lasham Gliding Society (médias fév. 2024, consulté 18/11/2026)](https://www.lashamgliding.com/pages/simulator) utilise un cockpit fixe Condor/Oudie pour la gestion de circuit, les casses de câble/remorqué et les vols hivernaux. En France, le programme [FFVP ePlaneur (lancé mars 2022, màj oct. 2026)](https://www.ffvp.fr/eplaneur) fédère l'entraînement club sur Condor.
* **[Fait]** **Architecture DIY type Condor** : les constructeurs sur [Condor Forums Hardware (actif nov. 2024+)](https://www.condorsoaring.com/forums/viewforum.php?f=31) conservent la timonerie d'origine (manche, palonnier sur câbles, aérofreins, crochet de largage), la découplent des gouvernes et l'instrumentent en USB via cartes Arduino ou Leo Bodnar, avec écran derrière découpe de planche de bord ou casque VR. Licence **Condor 3** à **85–120 $ USD** ([Cumulus Soaring, consulté 18/11/2026](https://www.cumulus-soaring.com/store/Condor3)).
* **[Estimation]** **Coûts observés sur conversions amateurs** : hors PC (~800–1 800 USD) et si la cellule est récupérée à vil prix/don club (0–1 500 USD), l'électronique capteurs + cartes USB revient à **~100–300 USD**, un poste mono-écran/VR à **~500–1 500 USD**, et un simulateur club multi-projecteurs complet à **~3 000–8 000+ USD**.
* **[Fait] / [Hypothèse] Leçons pour l'A60 Fauconnet** : cockpit étroit (**0,58 m** de largeur intérieure) et équilibre sur roue centrale arrière + patin avant en frêne ([A60-plans-et-simulateur.md, 18/11/2026](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-plans-et-simulateur.md)). **[Hypothèse]** Un **berceau rigide sous le patin avant** et une **découpe limitée au tronçon avant du treillis** sont indispensables avant toute installation pilote.

---

## 2. Retour d'efforts (FFB) sur manche et palonnier

| Solution FFB | Type / Architecture | Couple / Force (source + date) | Prix indicatif | Latence / Bus |
| :--- | :--- | :--- | :--- | :--- |
| **[VPforce Rhino](https://vpforcecontrols.com/)** | Base 2 axes + kits palonnier (`86BLF03/04`, firmware v1.0.18-5, 18/11/2026) | **9 Nm** continu (**~18,3 Nm** mod *Monster*, [VPforce Docs, 18/11/2026](https://vpforcecontrols.com/docs/)) | **[Estimation]** ~800–890+ € (kit DIY ~449 €) | USB HID FFB + télémétrie *TelemFFB* |
| **[Moza AB9](https://mozaracing.com/products/moza-ab9-ffb-base)** | Double servo sans encoche, ±20° (sortie sept. 2024) | **12 Nm** crête / **9 Nm** continu ([Moza, sept. 2024](https://mozaracing.com/products/moza-ab9-ffb-base)) | **[Estimation]** ~499–549 $ USD | USB **1 000 Hz** ([Moza, sept. 2024](https://mozaracing.com/products/moza-ab9-ffb-base)) |
| **[FFBeast](https://ffbeast.github.io/)** | Open/DIY BLDC forte puissance (manche + palonnier rail linéaire) | **20–60 Nm** manche ; **25–30+ kg** sur ±8,5 cm palonnier ([FFBeast, 18/11/2026](https://ffbeast.github.io/)) | **[Estimation]** ~835–1 020+ $ assemblé | DirectX USB HID PID + *FFBeast Commander* |
| **[OpenFFBoard](https://github.com/Ultrawipf/OpenFFBoard)** | Open source STM32F407 + TMC4671 / ODrive (v16.x, fin 2025) | **10–24+ Nm** selon moteur ([OpenFFBoard, fin 2025](https://github.com/Ultrawipf/OpenFFBoard)) | **[Estimation]** ~190 $ cartes seules (hors moteur/alim) | USB HID PID natif jusqu'à **1 000 Hz** |

* **[Fait]** **Modèle physique de charge de gouverne** : sur commandes réversibles de planeur, le couple ressenti suit le moment de charnière $H = C_h \cdot q \cdot S_c \cdot c_c$ avec $q = \frac{1}{2}\rho V^2$ et $C_h = C_{h0} + C_{h\alpha}\alpha + C_{h\delta}\delta + C_{h\beta}\beta$, complété par l'amortissement de timonerie et les effets de décrochage ([EASA CS-22, éd. 14/11/2003, Am. 3 du 17/09/2021](https://www.easa.europa.eu/en/document-library/certification-specifications/cs-22-sailplanes-and-powered-sailplanes)). **CS 22.397** fixe les efforts limites pilotes structurels à **35 daN (350 N)** en profondeur, **20 daN (200 N)** aux ailerons et **80–90 daN** au palonnier (CS 22.395 dimensionne les commandes à **≥ 125 %** des moments calculés).
* **[Hypothèse] Recommandation A60** : un manche réel de planeur a un bras de levier long (couple amplifié) ; un FFB **≥ 12–20 Nm** sur le manche (type Rhino Monster / OpenFFBoard BLDC / FFBeast) et une liaison directe par câble/poulie sur palonnier FFBeast/OpenFFBoard pilotés en **USB HID PID à 1 000 Hz** (ou protocole série/CAN temps réel à **≥ 500–1 000 Hz** depuis le moteur physique à 240–400 Hz) évitent la latence du *DirectInput* Windows tout en restituant l'effort proportionnel à $V^2$ (mou à 55 km/h, ferme à 180 km/h).

---

## 3. Capteurs à effet Hall, interfaces HID / Arduino / MobiFlight et Rust

* **[Fait]** **AS5048A vs AS5600** :
  * **AS5048A** ([Infineon, datasheet v1-11 du 29/01/2018](https://www.infineon.com/cms/en/product/sensor/angle-sensors/as5048a/)) : **14 bits** (**16 384 pas/tour**, **0,0219°/LSB**), bus **SPI** (chaînable ou multi-CS), bruit RMS typique **2,73 LSB** (~0,06–0,07°), précision système jusqu'à **0,05°** après calibration.
  * **AS5600** ([Infineon, datasheet v1-06 du 20/06/2018](https://www.infineon.com/cms/en/product/sensor/angle-sensors/as5600/)) : **12 bits** (**4 096 pas/tour**, **~0,088°/LSB**), bus **I²C** à adresse fixe (nécessite un multiplexeur type TCA9548A au-delà d'un capteur) ou sortie analogique/PWM.
* **[Fait]** **Limites Arduino Mega 2560 vs RP2040 / MobiFlight** : [MobiFlight Connector v11.3.1 (06/10/2026)](https://github.com/MobiFlight/MobiFlight-Connector) pilote nativement X-Plane/MSFS et gère boutons, encodeurs et LEDs sur Mega 2560 (**16 entrées analogiques**, [MobiFlight, consulté 18/11/2026](https://github.com/MobiFlight/MobiFlight-Connector)), mais l'ATmega2560 n'est **pas** un périphérique USB HID Joystick natif (passage série/vJoy requis) ; à l'inverse, un **RP2040** (logique **3,3 V** stricte sur ADC, [MobiFlight, consulté 18/11/2026](https://github.com/MobiFlight/MobiFlight-Connector)) ou Pro Micro émule un joystick USB HID natif sans couche intermédiaire.
* **[Fait] / [Hypothèse] Calibration et anti-bruit** : sur un débattement de manche de ±20°, un AS5048A 14 bits offre ~1 820 pas utiles par côté (~10,8 bits effectifs) ; condenser de découplage **100 nF** au plus près du capteur, aimant diamétral centré à **±0,5 mm** **[Estimation]**, moyenne exponentielle/hystérésis 1–2 LSB et table de linéarisation multi-points (les renvois de timonerie de l'A60 étant non linéaires).
* **[Fait]** **Écosystème Rust (vérifié nov. 2026)** :
  * Côté PC simulateur : [`gilrs` v0.11.2 (30/05/2026)](https://crates.io/crates/gilrs) pour joysticks/FFB standard, [`hidapi` v2.6.7 (27/08/2026)](https://crates.io/crates/hidapi) pour rapports HID bruts (VID/PID dédiés, FFB sans DirectInput), [`serialport` v4.10.1 (08/09/2026)](https://crates.io/crates/serialport) pour liaison série CDC (MobiFlight/Arduino).
  * Côté firmware embarqué `no_std` (RP2040/STM32) : [`usbd-hid` v0.10.2 (02/09/2026)](https://crates.io/crates/usbd-hid) et [`embassy-usb` (crates.io, 18/11/2026)](https://crates.io/crates/embassy-usb).

---

## 4. Bass shakers et haptique dédiés au planeur

* **[Fait]** **Matériel et pile logicielle** : un transducteur type [Dayton Audio BST-1 (**50 W RMS**, manuel 17/12/2015)](https://www.daytonaudio.com/product/1245/bst-1-high-power-pro-tactile-bass-shaker-50-watts) boulonné directement au treillis/baquet (jamais découplé par mousse), piloté via [SimHub ShakeIt V3 (wiki 14/10/2020)](https://github.com/SHWotever/SimHub/wiki/ShakeIt-V3-Effects-configuration) ou [SimShaker for Aviators (v3.0/3.1 .NET 8, fin 2024)](https://simshaker-for-aviators.github.io/) ; **[Estimation]** boucle à **60 Hz** sur sortie audio **16 bits / 48 kHz** dédiée. **[Hypothèse]** Dans notre propre moteur Rust, générer la synthèse haptique directement depuis la physique (240–400 Hz) supprime tout pont tiers.
* **[Estimation] Signaux planeur à séparer en bandes de fréquences** (silence complet en vol calme laminaire pour maximiser le contraste) :
  1. **Roulement piste / patin en frêne (15–25 Hz)** : impact de toucher sur roue + frottement continu haute rugosité sur le patin avant à l'atterrissage (spécifique A60).
  2. **Sortie des aérofreins DFS (20–30 Hz)** : vibration sourde proportionnelle au % d'ouverture × $q$.
  3. **Pré-décrochage / buffet d'empennage (35–50 Hz)** : tremblement net déclenché à l'approche du $C_{L,\max}$ (55 km/h sur A60).
  4. **Largage câble / treuillage (impulsion 25–40 Hz + secousse sèche)** : claquement de crochet et tension cyclique de câble.
  5. **Turbulence / cisaillement d'entrée de thermique (18–35 Hz)** : impulsion asymétrique brève à la traversée de cisaillement.

---

## 5. Numérisation d'un planeur ancien sans plans et reconstitution aérodynamique

* **[Fait]** **Chaîne publiée photogrammétrie/scan → polaire** : Bucur & Lupuleasa ([Review of the Air Force Academy, 20/09/2026](https://www.afahc.ro/ro/reviste/2026_1.html)) ont reconstitué la géométrie d'un motoplaneur sans CAO constructeur par photogrammétrie rapprochée, extrait les profils en coupes 2D et validé les polaires $C_L/C_D$ et dérivées de stabilité sous **XFLR5** (VLM). Les outils de référence ([XFOIL 6.99](https://web.mit.edu/drela/Public/web/xfoil/), [AVL](https://web.mit.edu/drela/Public/web/avl/), [XFLR5](https://www.xflr5.tech/), base [UIUC](https://m-selig.ae.illinois.edu/ads/coord_database.html)) sont détaillés dans [02-technique-physique-moteur-donnees.md](file:///C:/Users/trufa/Documents/flight-glider/docs/recherche/02-technique-physique-moteur-donnees.md) (§1 et §3).
* **[Fait]** **Mesure des inerties ($I_{xx}, I_{yy}, I_{zz}$) au pendule bifilaire** : méthode normalisée par [NACA Report 467 (01/01/1934)](https://ntrs.nasa.gov/citations/19930091541) : $I = \frac{m \cdot g \cdot d^2 \cdot T^2}{4 \pi^2 L}$ (petites oscillations, câbles inextensibles, prise en compte de l'inertie du berceau et de l'air entraîné).
* **[Hypothèse] Protocole adapté à l'A60 Fauconnet** :
  1. **Avant découpe** : si les ailes existent encore, scan 3D laser/lumière structurée du bord d'attaque et des vrillages tous les 50 cm (pour lever l'ambiguïté entre profils Mü 14 % / Clark Y / MU symétrique de saumon relevée dans [A60-plans-et-simulateur.md](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-plans-et-simulateur.md)), relevé complet des débattements mécaniques de gouvernes au rapporteur numérique, pesée 3 points et pendule bifilaire.
  2. **Pendant découpe** : pesée des sous-ensembles coupés pour conserver les bras de levier exacts, numérisation complète du poste de pilotage (ergonomie, position manche/palonnier/siège) pour caler le modèle 3D cockpit au millimètre près.
  3. **Calage aéro** : XFOIL sur profils relevés → AVL/XFLR5 pour dérivées et moments de charnière $C_{h\alpha}, C_{h\delta}$ → calage sur la polaire publiée A60 (**finesse 29 à 73 km/h**, **chute mini 0,58 m/s à 64 km/h**, [A60-plans-et-simulateur.md, 18/11/2026](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-plans-et-simulateur.md)).

---

## 6. VR et écrans dans un vrai cockpit

* **[Fait]** **Spécificités A60** : la verrière plexiglas de l'A60 est **entièrement déposée** pour monter à bord ([A60-plans-et-simulateur.md, 18/11/2026](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-plans-et-simulateur.md)), ce qui évite tout choc de casque VR contre l'arceau et supprime les reflets parasites sur plexiglas en usage écran/projecteur ; toutefois, en poste fixe étroit (**0,58 m**), garder le baquet réel impose un réglage précis du point œil pilote.
* **[Fait]** **VR pure vs Réalité Mixte (Passthrough)** :
  * **[Meta Quest 3 (oct. 2023)](https://www.meta.com/quest/quest-3/)** : **~25 PPD** en VR pure, passthrough couleur ~**18 PPD** (caméras 4 MP, [datasheet Meta, consultée 18/11/2026](https://www.meta.com/legal/quest/quest-3-datasheet/)), latence passthrough **[Estimation]** ~31–40 ms (trop floue/bruitée en pièce sombre pour lire des cadrans mécaniques fins, mais suffisante pour situer ses mains et le manche réel via masque chroma/OpenXR).
  * **[Varjo XR-4 (nov. 2023)](https://varjo.com/start/xr-4/)** : **51 PPD** VR, passthrough **33 PPD** (**51 PPD** sur Focal Edition, caméras 20 MP), latence passthrough annoncée ~**22 ms**, contrôle manuel d'exposition et calibration par marqueurs fiduciels ([Varjo XR-4 User Guide, consulté 18/11/2026](https://assets.varjo.com/documentation/XR-4/Varjo_XR-4_Focal_Edition_User_Guide.pdf)), tarif entreprise **3 990–9 990 $ USD** (lancement nov. 2023).
* **[Fait]** **Calage tête/corps** : sans plateforme mobile, aucune compensation de mouvement n'est requise, mais si une plateforme est ajoutée ultérieurement, [`OpenXR-MotionCompensation` (GitHub, actif 2022–2026)](https://github.com/BuzzteeBear/OpenXR-MotionCompensation) annule les mouvements du châssis dans le casque.
* **[Hypothèse] Recommandation RTX 3080 Laptop (8 Go VRAM)** : **VR pure (Quest 3 / OpenXR) verrière déposée** avec jumeau numérique du cockpit A60 scanné au millimètre (mains posées sur le vrai manche/palonnier/levier AF coïncidant exactement avec le cockpit 3D après calibration 1 point au démarrage), complétée par un mode **écran unique/triple 2D** sans casque pour le débogage et l'instruction partagée. Éviter le passthrough vidéo continu gourmand tant que le cockpit virtuel reproduit fidèlement les commandes.

---

## 7. Sécurité électrique et mécanique d'un cockpit actionné

* **[Fait]** **Sécurité couple et arrêt d'urgence (E-STOP / STO)** : les moteurs Direct Drive dépassent couramment **9–32 Nm** (ex. Simucube 2 jusqu'à **32 Nm**, [Simucube 2 User Guide v3.0, 31/07/2020](https://granitedevices.com/wiki/File:Simucube_2_User_Guide.pdf)), exposant à des entorses/fractures du poignet ou coincements lors d'oscillations logicielles (bugs FFB ou saturation) ; il faut un **coup-de-poing d'arrêt d'urgence hardware** câblé en **Catégorie 0 / Safe Torque Off (STO)** coupant directement l'étage de puissance moteur indépendamment du PC, sans réarmement automatique (principes **NF EN ISO 13849-1**, [INRS ED 6310, consulté 18/11/2026](https://www.inrs.fr/media?refINRS=ED%206310)). [OpenFFBoard (fin 2025)](https://github.com/Ultrawipf/OpenFFBoard) prévoit une broche matérielle `E-Stop` dédiée et le blocage de l'étage `Enable` du driver.
* **[Fait]** **Mise à la terre du treillis métallique A60** : le fuselage de l'A60 est un **treillis en tubes d'acier soudés** ([A60-plans-et-simulateur.md, 18/11/2026](file:///C:/Users/trufa/Documents/flight-glider/docs/sources/A60-plans-et-simulateur.md)) ; **[Estimation]** selon les règles usuelles basse tension (NF C 15-100 / IEC 60364), toute masse métallique accessible proche d'alimentations secteur (ampli bass shaker, alim FFB 24–48 V, PC) doit être reliée par une **liaison équipotentielle à la terre (PE)** sur circuit protégé par **différentiel ≤ 30 mA**, avec isolation galvanique (USB isolé) ou alimentations classe II/TBTS certifiées.
* **[Hypothèse] Protections mécaniques spécifiques A60** : installer des **butées mécaniques de fin de course** solides avant les butées internes de capteurs, limiter le couple logiciel au démarrage (*soft-start*) jusqu'à validation pilote assis, carteriser les poulies/courroies/renvois de palonnier contre tout pincement de pieds ou vêtements dans le cockpit étroit (0,58 m), et poser le berceau avant pour empêcher le basculement sur le patin.

---

## Ce que je n'ai pas pu établir

1. **Données propres à l'Avialsa A60 Fauconnet** : débattements exacts des gouvernes, coefficients de moment de charnière ($C_{h0}, C_{h\alpha}, C_{h\delta}$), efforts réels mesurés au manche en vol, et moments d'inertie ($I_{xx}, I_{yy}, I_{zz}$) — absents du TCDS EASA.A.099 et de la documentation publique accessible ; à obtenir via la liasse d'Espace Air Passion (Angers) et mesures directes sur cellule.
2. **État physique réel de la cellule acquise** : présence ou non des ailes/empennages/verrière, état de la timonerie et corrosion des tubes acier avant découpe.
3. **Coût détaillé vérifié d'une conversion A60 / Ka8 complète** : les forums ne publient pas de devis complets homogènes pour une conversion avec FFB double axe + bass shakers ; les montants ci-dessus restent des **[Estimation]** par poste.
4. **Budget exact de latence passthrough en VR sur RTX 3080 Laptop (8 Go VRAM)** sous Bevy/OpenXR avec moteur physique 240–400 Hz : non mesuré à ce stade.
