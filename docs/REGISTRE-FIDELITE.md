# Registre de fidélité — Flight Glider (NG-10)

> **Avertissement fondamental (NG-10) :** **Flight Glider est un outil pédagogique et de simulation NON HOMOLOGUÉ.** Aucun modèle aérodynamique, procédure de formation, valeur de câble ou performance d'appareil ne prétend remplacer un manuel de vol certifié ni l'instruction en club.

Classification explicite des niveaux de fidélité :
- **`Constructeur`** : issu d'une fiche de navigabilité (TCDS EASA), d'un manuel de vol constructeur ou d'une source officielle citée.
- **`Mesure`** : issu de données géographiques ou climatiques réelles mesurées (IGN RGE ALTI / BD ORTHO / ERA5 / traces IGC).
- **`Estime`** : déduit par calcul d'avant-projet (Helmbold, bilan énergétique, tables FlightGear XML non recalées sur vol réel) ou repli documenté.
- **`Inconnu`** : paramètre non mesuré ou absent de nos sources.

---

## 1. Planeurs et avions : identité, capacités et configurations

> Généré par `tools/gen_registre_fidelite.py` depuis `assets/aircraft/*/aircraft.toml` : ne pas modifier à la main.
>
> Statut de chaque donnée : **S** = source (publiée, URL citée), **E** = estimé (calcul ou source secondaire), **inconnu** = introuvable (aucun chiffre inventé). Le cœur de simulation lit les mêmes manifestes (`fg_vol::sdk::capacites`) et refuse les commandes que l'appareil n'a pas.

### 1.1 Identité par couche (géométrie, physique, cockpit, validation)

| Appareil | Géométrie (modèle 3D, provenance) | Physique (cellule réellement simulée) | Cockpit | Validation par source ou instructeur |
|---|---|---|---|---|
| **Schleicher ASH 31 Mi** (`ash31`) | `assets/models/planeurs/ash31mi.glb` (GPL-2.0-or-later, approved) | cellule propre (`Estime`, calage provisoire) | `assets/models/planeurs/ash31mi_cockpit.glb` | données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué ; interdit en formation validée |
| **Schleicher ASK 21** (`ask21`) | `assets/models/planeurs/ask21.ac` (GPL-2.0-or-later, approved) | cellule propre (`Estime`, calage provisoire) | `assets/models/cockpit/interior.ac` | données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué |
| **Schleicher ASK 21 Mi** (`ask21mi`) | `assets/models/planeurs/ask21_mi.glb` (GPL-2.0-or-later, approved) | cellule propre (`Estime`, calage provisoire) | `assets/models/planeurs/ask21_cockpit.glb` | données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué ; interdit en formation validée |
| **Schleicher ASW 20** (`asw20`) | `assets/models/planeurs/asw20.glb` (GPL-2.0-or-later, approved) | cellule propre (`Estime`, calage provisoire) | `assets/models/planeurs/asw20_cockpit.glb` | données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué ; interdit en formation validée |
| **Glaser-Dirks DG-101G** (`dg101g`) | `assets/models/planeurs/dg101g.glb` (GPL-2.0-or-later, approved) | cellule propre (`Estime`, calage provisoire) | `assets/models/planeurs/dg101g_cockpit.glb` | données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué ; interdit en formation validée |
| **DG Flugzeugbau DG-500 Elan** (`dg500`) | `assets/models/planeurs/dg500.glb` (GPL-2.0-or-later, approved) | cellule propre (`Estime`, calage provisoire) | `assets/models/planeurs/dg500_cockpit.glb` | données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué ; interdit en formation validée |
| **DG Flugzeugbau DG-500 Elan Trainer** (`dg500t`) | `assets/models/planeurs/dg500_trainer.glb` (GPL-2.0-or-later, approved) | cellule propre (`Estime`, calage provisoire) | `assets/models/planeurs/dg500_trainer_cockpit.glb` | données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué ; interdit en formation validée |
| **Schempp-Hirth Discus-2c** (`discus2c`) | `assets/models/planeurs/discus2c.glb` (GPL-2.0-or-later, approved) | cellule propre (`Estime`, calage provisoire) | `assets/models/planeurs/discus2c_cockpit.glb` | données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué ; interdit en formation validée |
| **Robin DR400-180R Remorqueur** (`dr400_180r`) | `assets/models/remorqueur/dr400_180r.glb` (CC0-1.0, approved) | modèle de remorqueur IA (pas de corps rigide) | aucun cockpit propre (cockpit générique) | données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué ; interdit en formation validée |

### 1.2 Capacités

| Appareil | Train | Volets | Ballast eau | Ballast queue | Moteur | Formation validée | Fidélité du modèle de vol |
|---|---|---|---|---|---|---|---|
| **Schleicher ASH 31 Mi** (`ash31`) | rentrant (S) | oui (S) | oui (S) | oui (S) | autonome (S) | interdite (`[PROTOTYPE]`) | `Estime` |
| **Schleicher ASK 21** (`ask21`) | fixe (S) | non (E) | non (E) | oui (S) | aucun (S) | autorisée | `Estime` |
| **Schleicher ASK 21 Mi** (`ask21mi`) | fixe (S) | non (E) | non (E) | oui (S) | autonome (S) | interdite (`[PROTOTYPE]`) | `Estime` |
| **Schleicher ASW 20** (`asw20`) | rentrant (S) | oui (S) | oui (S) | non (E) | aucun (S) | interdite (`[PROTOTYPE]`) | `Estime` |
| **Glaser-Dirks DG-101G** (`dg101g`) | rentrant (S) | non (E) | oui (S) | inconnu | aucun (S) | interdite (`[PROTOTYPE]`) | `Estime` |
| **DG Flugzeugbau DG-500 Elan** (`dg500`) | rentrant (S) | oui (S) | oui (S) | inconnu | aucun (S) | interdite (`[PROTOTYPE]`) | `Estime` |
| **DG Flugzeugbau DG-500 Elan Trainer** (`dg500t`) | fixe (S) | non (E) | non (E) | inconnu | aucun (S) | interdite (`[PROTOTYPE]`) | `Estime` |
| **Schempp-Hirth Discus-2c** (`discus2c`) | rentrant (S) | non (E) | oui (S) | oui (S) | aucun (S) | interdite (`[PROTOTYPE]`) | `Estime` |
| **Robin DR400-180R Remorqueur** (`dr400_180r`) | fixe (S) | oui (S) | non (E) | non (E) | piston (S) | interdite (`[PROTOTYPE]`) | `Estime` |

### 1.3 Configurations

#### Schleicher ASH 31 Mi (`ash31`)

| Paramètre | 21 m (défaut) | 18 m |
|---|---|---|
| Envergure | 21 m (S) | 18 m (S) |
| Surface alaire | 13,16 m² (S) | 11,83 m² (S) |
| Winglets | oui (S) | oui (S) |
| Masse à vide | 455 kg (S) | 445 kg (S) |
| Masse maximale | 700 kg (S) | 630 kg (S) |
| Pilote (min) | 70 kg (S) | 70 kg (S) |
| Pilote (max) | 115 kg (S) | 115 kg (S) |
| Ballast d'eau (max) | 140 kg (S) | 120 kg (S) |
| Ballast de queue (max) | 6 kg (S) | 6 kg (S) |
| Centrage avant | 290 mm (S) | 290 mm (S) |
| Centrage arrière | 380 mm (S) | 410 mm (S) |
| VNE | 270 km/h (S) | 270 km/h (S) |
| VA | 200 km/h (S) | 200 km/h (S) |
| VT (remorquage avion) | 160 km/h (S) | 160 km/h (S) |
| VW (treuil) | 130 km/h (S) | 130 km/h (S) |
| Finesse maximale | 56  (S) | 50  (E) |
| Vitesse de finesse max | inconnu | inconnu |
| Chute minimale | 0,47 m/s (S) | 0,55 m/s (S) |
| Vitesse de chute mini | inconnu | inconnu |
| Décrochage | 90 km/h (E) | 90 km/h (E) |
| Masse de la polaire | 540 kg (S) | 530 kg (S) |

Repère de centrage : bord d'attaque de l'aile à la nervure d'emplanture (TCDS EASA.A.538, A.III.17).

Réserves : Polaire 21 m et motorisation solo estimées.

Modèle 3D : `assets/models/planeurs/ash31mi.glb`. Sources citées :
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.2, p. 5 : « Retractable landing gear with brake »)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.12.3, p. 6 : crans 1 à 6 et L, VFE par cran)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.2, p. 5 : aérofreins de type Schempp-Hirth sur l'extrados)
- https://www.alexander-schleicher.de/en/flugzeuge/ash-31-mi/ (Technical Data : ballast d'eau d'aile 140 l / 120 l)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/310_TM02_E_HB.pdf (MM p. 6.20-6.21 : lest de trim fixe de dérive, 6 kg max, option ; pas de réservoir d'eau de dérive)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.5, p. 5 : Austro Engine IAE50R-AA, 35,8 kW ; décollage autonome A.III.14)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.9, p. 6 : crochet de nez Tost E 72 / E 75 / E 85)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.9, p. 6 : crochet de sécurité Tost Europa G 72 / G 73 / G 88)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.4, p. 5)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.4, p. 5 ; 13,2 m2 arrondi chez le constructeur)
- https://www.alexander-schleicher.de/wp-content/uploads/2021/06/AS-Einzelprosp-31-de-15-04-k.pdf (p. 2 : winglets démontables, les mêmes en 18 m et 21 m ; hauteur 0,45 m)
- https://www.alexander-schleicher.de/en/flugzeuge/ash-31-mi/ (Technical Data, valeur approximative ; pesée type 445 à 455 kg dans https://www.alexander-schleicher.de/wp-content/uploads/2015/02/310_TM02_E_HB.pdf)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.15.1, p. 7 ; 640 kg sans eau avec réservoirs d'aile carburant)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/310_TM02_E_HB.pdf (FM p. 7.39 : parachute compris, valeur de l'abaque ; le placard réel dépend de la pesée)
- https://www.alexander-schleicher.de/en/flugzeuge/ash-31-mi/ (Technical Data « Useful load, max. » ; l'abaque du manuel d'entretien cite 120 kg)
- https://www.alexander-schleicher.de/en/flugzeuge/ash-31-mi/ (Technical Data ; sacs de série d'environ 2 x 45 L, système 140 L en option)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/310_TM02_E_HB.pdf (MM p. 6.20-6.21, lest de trim de dérive)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.16, p. 7)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.12.2, p. 6)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.12.1, p. 6)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.12.3, p. 6 : remorquage par avion)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.12.3, p. 6 : treuil)
- https://www.alexander-schleicher.de/en/flugzeuge/ash-31-mi/ (Technical Data « Best glide ratio » ; vitesse et masse non publiées)
- https://www.alexander-schleicher.de/wp-content/uploads/2021/06/AS-Einzelprosp-31-de-15-04-k.pdf (p. 1 Technical data : 0,47 m/s à 540 kg)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/07/310_TM04_E_HB.pdf (FM § 2.3, p. 2.5 : limite basse de l'arc vert 99 km/h divisée par 1,1, règle de marquage reprise d'un autre manuel, non confirmée pour l'ASH 31 Mi ; masse maximale)
- https://www.alexander-schleicher.de/wp-content/uploads/2021/06/AS-Einzelprosp-31-de-15-04-k.pdf (p. 1 Technical data : masse associée au taux de chute minimal 0,47 m/s)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.4, p. 5 ; 11,9 m2 arrondi chez le constructeur)
- https://www.alexander-schleicher.de/en/flugzeuge/ash-31-mi/ (Technical Data, valeur approximative ; pesée 439 kg dans https://www.alexander-schleicher.de/wp-content/uploads/2015/02/310_TM02_E_HB.pdf)
- https://www.easa.europa.eu/en/downloads/7088/en (A.III.15.1, p. 7)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/310_TM02_E_HB.pdf (FM p. 7.39 : parachute compris, valeur de l'abaque)
- https://www.alexander-schleicher.de/en/flugzeuge/ash-31-mi/ (Technical Data « Useful load, max. »)
- https://www.alexander-schleicher.de/en/flugzeuge/ash-31-mi/ (Technical Data)
- https://www.alexander-schleicher.de/en/flugzeuge/ash-31-mi/ (Technical Data : « > 50 », borne basse publiée, valeur exacte non publiée)
- https://www.alexander-schleicher.de/wp-content/uploads/2021/06/AS-Einzelprosp-31-de-15-04-k.pdf (p. 1 Technical data : 0,55 m/s à 530 kg)
- https://www.alexander-schleicher.de/wp-content/uploads/2021/06/AS-Einzelprosp-31-de-15-04-k.pdf (p. 1 Technical data : masse associée au taux de chute minimal 0,55 m/s)

#### Schleicher ASK 21 (`ask21`)

| Paramètre | 17 m (défaut) |
|---|---|
| Envergure | 17 m (S) |
| Surface alaire | 17,95 m² (S) |
| Winglets | inconnu |
| Masse à vide | 360 kg (S) |
| Masse maximale | 600 kg (S) |
| Pilote (min) | 70 kg (S) |
| Pilote (max) | 110 kg (S) |
| Ballast d'eau (max) | 0 kg (E) |
| Ballast de queue (max) | 12 kg (S) |
| Centrage avant | 234 mm (S) |
| Centrage arrière | 469 mm (S) |
| VNE | 280 km/h (S) |
| VA | 180 km/h (S) |
| VT (remorquage avion) | 180 km/h (S) |
| VW (treuil) | 150 km/h (S) |
| Finesse maximale | 34  (S) |
| Vitesse de finesse max | 90 km/h (S) |
| Chute minimale | 0,65 m/s (S) |
| Vitesse de chute mini | 68 km/h (E) |
| Décrochage | 74 km/h (S) |
| Masse de la polaire | inconnu |

Repère de centrage : bord d'attaque de l'aile à la nervure d'emplanture (TCDS EASA.A.221, A.III.10).

Réserves : Dérivées de vrille et dérapage profond non validées sur vol réel ; Efforts exacts au palonnier et aux aérofreins non relevés au dynamomètre ; Jeux mécaniques de timonerie.

Modèle 3D : `assets/models/planeurs/ask21.ac`. Sources citées :
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.2 : « non-retractable landing gear with nose wheel and shock-absorbing, braked main wheel »)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.2 ne décrit que des aérofreins sur l'extrados, aucun volet de courbure)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.2 : airbrakes on the upper wing side)
- aucun réservoir d'eau dans la description du TCDS https://www.easa.europa.eu/en/downloads/7234/en ni dans l'équipement constructeur https://www.alexander-schleicher.de/en/flugzeuge/ask-21/
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf (lest de vrille : jusqu'à 12 plaques de 1 kg sur la dérive, option, non vidangeable)
- https://www.easa.europa.eu/en/downloads/7234/en (ASK 21 pur ; l'ASK 21 Mi motorisé est une variante distincte)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.5 : crochet de nez E 72 / E 75 / E 85)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.5 : crochet de sécurité Europa G 72 / G 73 / G 88 ; position non publiée)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.4)
- https://www.alexander-schleicher.de/en/flugzeuge/ask-21/ (Technical data ; ~365 kg dans le prospectus https://www.alexander-schleicher.de/wp-content/uploads/2015/04/AS-Einzelprosp-ASK-21-2015-k.pdf)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.9)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf (siège avant, pilote et parachute ; manuel d'entretien p. 32)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf (pour chacun des deux sièges)
- aucun réservoir d'eau publié (voir capacité water_ballast)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf (12 plaques de 1 kg, vols à deux pilotes)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.10)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.7)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/04/AS-Einzelprosp-ASK-21-2015-k.pdf (Technical data)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/04/AS-Einzelprosp-ASK-21-2015-k.pdf (Technical data, « bei ~90 km/h »)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/04/AS-Einzelprosp-ASK-21-2015-k.pdf (Technical data, un pilote)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (polaire « ASK-21 », 468 kg ; ajustement quadratique des 3 points : 0,66 m/s à 68,1 km/h ; XCSoar GPL-2.0-or-later ; Jane's 1988-89 donne 67 km/h)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf (manuel de vol p. 26, biplace 600 kg sans aérofreins)

#### Schleicher ASK 21 Mi (`ask21mi`)

| Paramètre | 17 m (défaut) |
|---|---|
| Envergure | 17 m (S) |
| Surface alaire | 17,95 m² (S) |
| Winglets | inconnu |
| Masse à vide | 455 kg (E) |
| Masse maximale | 705 kg (S) |
| Pilote (min) | 70 kg (S) |
| Pilote (max) | 110 kg (S) |
| Ballast d'eau (max) | 0 kg (E) |
| Ballast de queue (max) | 12 kg (S) |
| Centrage avant | 234 mm (S) |
| Centrage arrière | 469 mm (S) |
| VNE | 280 km/h (S) |
| VA | 180 km/h (S) |
| VT (remorquage avion) | 180 km/h (S) |
| VW (treuil) | 150 km/h (S) |
| Finesse maximale | 33  (E) |
| Vitesse de finesse max | inconnu |
| Chute minimale | 0,71 m/s (E) |
| Vitesse de chute mini | inconnu |
| Décrochage | inconnu |
| Masse de la polaire | 560 kg (E) |

Repère de centrage : bord d'attaque de l'aile à la nervure d'emplanture (TCDS EASA.A.221, A.III.10).

Réserves : Polaire et masse à vide estimées ; Cotes de la baie moteur estimées.

Modèle 3D : `assets/models/planeurs/ask21_mi.glb`. Sources citées :
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.2 : « non-retractable landing gear with nose wheel and shock-absorbing, braked main wheel »)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.2 ne décrit que des aérofreins sur l'extrados, aucun volet de courbure)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.2 : airbrakes on the upper wing side)
- aucun réservoir d'eau dans la description du TCDS https://www.easa.europa.eu/en/downloads/7234/en ni dans l'équipement constructeur https://www.alexander-schleicher.de/en/flugzeuge/ask-21/
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf (lest de vrille : jusqu'à 12 plaques de 1 kg sur la dérive, option, non vidangeable)
- https://www.easa.europa.eu/en/downloads/7234/en (section B : IAE 50R-AA 37,3 kW, hélice AS2F1-1/R153-92-N1 escamotable)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.5 : crochet de nez E 72 / E 75 / E 85)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.5 : crochet de sécurité Europa G 72 / G 73 / G 88 ; position non publiée)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.4)
- cellule ASK 21 plus groupe motopropulseur : ordre de grandeur, pesée non retrouvée
- https://www.easa.europa.eu/en/downloads/7234/en (B.III.12)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf (siège avant, pilote et parachute ; manuel d'entretien p. 32)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf (pour chacun des deux sièges)
- aucun réservoir d'eau publié (voir capacité water_ballast)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf (12 plaques de 1 kg, vols à deux pilotes)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.10)
- https://www.easa.europa.eu/en/downloads/7234/en (A.III.7)
- https://www.easa.europa.eu/en/downloads/7234/en (aucune finesse au TCDS : celle de l'ASK 21, un peu réduite par les trappes)
- https://www.easa.europa.eu/en/downloads/7234/en (ASK 21 à 468 kg mis à l'échelle de la racine de la masse)
- https://www.easa.europa.eu/en/downloads/7234/en (masse type en biplace)

#### Schleicher ASW 20 (`asw20`)

| Paramètre | 15 m (défaut) | 16,59 m (ASW 20 L) |
|---|---|---|
| Envergure | 15 m (S) | 16,59 m (S) |
| Surface alaire | 10,5 m² (S) | 11,05 m² (S) |
| Winglets | non (E) | inconnu |
| Masse à vide | 255 kg (S) | 260 kg (S) |
| Masse maximale | 454 kg (S) | 380 kg (S) |
| Pilote (min) | inconnu | inconnu |
| Pilote (max) | 115 kg (E) | 115 kg (E) |
| Ballast d'eau (max) | 120 kg (S) | 0 kg (S) |
| Ballast de queue (max) | inconnu | inconnu |
| Centrage avant | 240 mm (S) | 240 mm (S) |
| Centrage arrière | 360 mm (S) | 360 mm (S) |
| VNE | 265 km/h (S) | 250 km/h (S) |
| VA | 175 km/h (S) | 160 km/h (S) |
| VT (remorquage avion) | 175 km/h (S) | 160 km/h (S) |
| VW (treuil) | 120 km/h (S) | 120 km/h (S) |
| Finesse maximale | 42  (S) | 45,5  (S) |
| Vitesse de finesse max | 109 km/h (E) | inconnu |
| Chute minimale | 0,59 m/s (S) | 0,55 m/s (S) |
| Vitesse de chute mini | 91 km/h (E) | inconnu |
| Décrochage | 65 km/h (E) | inconnu |
| Masse de la polaire | inconnu | inconnu |

Repère de centrage : bord d'attaque de la nervure d'emplanture (TCDS EASA.A.603, p. 9).

Réserves : Polaire à volets estimée non validée en vol d'essai.

Modèle 3D : `assets/models/planeurs/asw20.glb`. Sources citées :
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/201_TM15_E_HB.pdf (FM p. 7 I.6 : sprung retractable landing gear with hydraulic brake)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/201_TM35_E_HB.pdf (MM p. 7 : volets -12°, -6°, 0°, +9°, +38° ; manuel de l'ASW 20 B)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/201_TM35_E_HB.pdf (MM p. 8 : aérofreins Schempp-Hirth sur l'extrados seulement)
- https://www.alexander-schleicher.de/en/flugzeuge/asw-20-baureihe (Technical Data : ballast d'eau d'aile 120 l pour l'ASW 20)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/201_TM35_E_HB.pdf (FM p. 15 : eau citée seulement dans les réservoirs d'aile ; lest de trim fixe, non vidangeable)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 7 : planeur, groupe motopropulseur TOP rapporté en option, hors périmètre)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/04/200_TM_UE_E.pdf (feuille 2, TN 16 : crochet de nez, option)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 9 : crochet de sécurité Europa G 72 / G 73 / G 88 près du centre de gravité)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 7, Dimensions)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/201_TM35_E_HB.pdf (MM p. 7, 1.3 Specification : 10,50 m2)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 7 : aucune mention de winglets de série ; kit tiers Lindner en option, TN 37)
- https://www.alexander-schleicher.de/en/flugzeuge/asw-20-baureihe (Technical Data, ASW 20)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 9, Maximum Masses Without TOP)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/201_TM35_E_HB.pdf (FM p. 19 : 115 kg pour l'ASW 20 B ; fiche BGA ASW 20 non relue)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 9)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 8)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 8 : remorquage par avion)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 8 : treuil)
- https://www.alexander-schleicher.de/en/flugzeuge/asw-20-baureihe (Technical Data ; vitesse et masse non publiées)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (polaire « ASW-20 », 377 kg ; ajustement quadratique des 3 points : finesse 42,4 ; XCSoar GPL-2.0-or-later, identique chez LK8000)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (polaire « ASW-20 », 377 kg ; ajustement quadratique : 0,66 m/s à 90,7 km/h ; XCSoar GPL-2.0-or-later)
- https://en.wikipedia.org/wiki/Schleicher_ASW_20 (ASW 20 B sans ballast, masse non précisée)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 13, ASW 20 L)
- https://www.alexander-schleicher.de/en/flugzeuge/asw-20-baureihe (Technical Data, ASW 20 L)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 16, ASW 20 L, 16,59 m, sans TOP)
- https://www.alexander-schleicher.de/wp-content/uploads/2015/02/201_TM35_E_HB.pdf (FM p. 19 : 115 kg pour l'ASW 20 B ; ASW 20 L non lu)
- https://www.alexander-schleicher.de/en/flugzeuge/asw-20-baureihe (Technical Data : pas de ballast d'eau en 16,59 m sur l'ASW 20 L)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 16)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 15, ASW 20 L 16,59 m)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 15)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 15 : remorquage par avion)
- https://www.easa.europa.eu/en/downloads/137512/en (p. 15 : treuil)

#### Glaser-Dirks DG-101G (`dg101g`)

| Paramètre | 15 m (défaut) |
|---|---|
| Envergure | 15 m (S) |
| Surface alaire | 11 m² (S) |
| Winglets | inconnu |
| Masse à vide | 230 kg (E) |
| Masse maximale | 418 kg (S) |
| Pilote (min) | inconnu |
| Pilote (max) | inconnu |
| Ballast d'eau (max) | 100 kg (E) |
| Ballast de queue (max) | inconnu |
| Centrage avant | 220 mm (S) |
| Centrage arrière | 357 mm (S) |
| VNE | 260 km/h (S) |
| VA | 165 km/h (S) |
| VT (remorquage avion) | 165 km/h (S) |
| VW (treuil) | 130 km/h (S) |
| Finesse maximale | 39  (E) |
| Vitesse de finesse max | 90 km/h (E) |
| Chute minimale | 0,59 m/s (E) |
| Vitesse de chute mini | 72 km/h (E) |
| Décrochage | 60 km/h (E) |
| Masse de la polaire | inconnu |

Repère de centrage : bord d'attaque de l'aile à la nervure d'emplanture (TCDS EASA.A.239, p. 20).

Réserves : Polaire et déflexion volets non validées en vol réel.

Modèle 3D : `assets/models/planeurs/dg101g.glb`. Sources citées :
- https://www.easa.europa.eu/en/downloads/7220/en (p. 19, section D : fuselage with retractable main wheel)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 5-20 : aérofreins d'extrados seulement, aucun volet ni VFE)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 19, section D : airbrakes on the upper wing surface)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 19, section D : water ballast)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 19, section D : sailplane sans section moteur ; le « G » désigne l'empennage)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 19, section D : crochet de nez E 85)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 19, section D : crochet spécial SH 72, position non précisée)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 19, section D ; seule envergure certifiée)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 19, section D ; valeur arrondie publiée)
- https://en.wikipedia.org/wiki/Glaser-Dirks_DG-100 (DG-100 d'origine, d'après Jane's 1982-83 ; pas la série G Elan)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 20, section D : avec ballast d'eau ; 385 kg sans ballast)
- https://en.wikipedia.org/wiki/Glaser-Dirks_DG-100 (DG-100 d'origine : 100 kg d'après Jane's 1982-83 ; capacité de la série G Elan non publiée)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 20, section D)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 20, section D : remorquage par avion)
- https://www.easa.europa.eu/en/downloads/7220/en (p. 20, section D : treuil)
- https://en.wikipedia.org/wiki/Glaser-Dirks_DG-100 (DG-100 d'origine, Jane's 1982-83 ; d'autres sources donnent 36 à 91 km/h)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (polaire « DG-101 G » : ajustement quadratique des 3 points 90,2/-0,65 ; 145,1/-1,62 ; 200/-3,75 : finesse 38,5 à 90,5 km/h ; masse de référence 315 kg inférieure à la masse à vide, donc vitesse indicative ; XCSoar GPL-2.0-or-later)
- https://en.wikipedia.org/wiki/Glaser-Dirks_DG-100 (DG-100 d'origine, Jane's 1982-83)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (polaire « DG-101 G » : 0,58 m/s à 71,7 km/h par ajustement quadratique ; masse de référence incohérente, vitesse indicative ; XCSoar GPL-2.0-or-later)
- https://all-aero.com/2025/01/08/glaser-dirks-dg-100-dg-101-elan-dg-100-dg-101 (DG-100, masse non précisée)

#### DG Flugzeugbau DG-500 Elan (`dg500`)

| Paramètre | 22 m (défaut) | 20 m à winglets |
|---|---|---|
| Envergure | 22 m (S) | 20 m (S) |
| Surface alaire | 18,29 m² (S) | 17,59 m² (S) |
| Winglets | non (E) | oui (S) |
| Masse à vide | 440 kg (E) | 390 kg (E) |
| Masse maximale | 750 kg (S) | 750 kg (S) |
| Pilote (min) | inconnu | inconnu |
| Pilote (max) | inconnu | inconnu |
| Ballast d'eau (max) | 160 kg (E) | inconnu |
| Ballast de queue (max) | inconnu | inconnu |
| Centrage avant | 185 mm (S) | 185 mm (S) |
| Centrage arrière | 480 mm (S) | 480 mm (S) |
| VNE | 270 km/h (S) | 270 km/h (S) |
| VA | 197 km/h (S) | 197 km/h (S) |
| VT (remorquage avion) | 197 km/h (S) | 197 km/h (S) |
| VW (treuil) | 140 km/h (S) | 140 km/h (S) |
| Finesse maximale | 47  (E) | 47  (E) |
| Vitesse de finesse max | inconnu | inconnu |
| Chute minimale | 0,54 m/s (E) | 0,54 m/s (E) |
| Vitesse de chute mini | inconnu | inconnu |
| Décrochage | inconnu | inconnu |
| Masse de la polaire | 655 kg (E) | 659 kg (E) |

Repère de centrage : bord d'attaque de l'aile à l'emplanture (TCDS EASA.A.233).

Réserves : Polaires estimées ; Masses à vide estimées ; Formes du fuselage relevées sur photo.

Modèle 3D : `assets/models/planeurs/dg500.glb`. Sources citées :
- https://www.easa.europa.eu/en/downloads/7224/en (A.III.2, C.III.2 : retractable central landing gear)
- https://www.easa.europa.eu/en/downloads/7224/en (A.III.2 : wingflaps)
- https://www.easa.europa.eu/en/downloads/7224/en (A.III.2 : Schempp-Hirth airbrakes on upper wing surface)
- https://www.easa.europa.eu/en/downloads/7224/en (A.III.2 : waterballast in wings)
- https://www.easa.europa.eu/en/downloads/7224/en (versions DG-500/22 et /20 ELAN ; les DG-500 M et MB motorisés sont des variantes distinctes)
- https://www.easa.europa.eu/en/downloads/7224/en (crochet de nez)
- https://www.easa.europa.eu/en/downloads/7224/en (crochet de centre de gravité)
- https://www.easa.europa.eu/en/downloads/7224/en (A.III.4)
- https://www.easa.europa.eu/en/downloads/7224/en (A.III.2 : aile en quatre tronçons, sans mention de winglets)
- ordre de grandeur de la classe biplace 22 m : aucune pesée constructeur retrouvée
- https://www.easa.europa.eu/en/downloads/7224/en (A.III.9)
- https://en.wikipedia.org/wiki/Glaser-Dirks_DG-500 (DG-500/22 : up to 160 kg of water ballast ; source secondaire)
- https://www.easa.europa.eu/en/downloads/7224/en (A.III, centrage)
- https://www.easa.europa.eu/en/downloads/7224/en (A.III, Air Speeds)
- https://www.easa.europa.eu/en/downloads/7224/en (A.III.7)
- https://github.com/AstroQuestStudio/SoaringEVO/blob/main/core/evo-engine/src/polar.rs (points estimés d'après les chiffres constructeur, pas dans le PolarStore XCSoar)
- https://github.com/AstroQuestStudio/SoaringEVO/blob/main/core/evo-engine/src/polar.rs (ajustement des 3 points)
- https://github.com/AstroQuestStudio/SoaringEVO/blob/main/core/evo-engine/src/polar.rs (masse de référence)
- https://www.easa.europa.eu/en/downloads/7224/en (C.III.4)
- https://www.easa.europa.eu/en/downloads/7224/en (C.III.2 : « 4-piece wings with winglets »)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (entrée « DG-500 (20m) », masse à vide)
- https://www.easa.europa.eu/en/downloads/7224/en (C.III.9)
- https://www.easa.europa.eu/en/downloads/7224/en (C.III, centrage)
- https://www.easa.europa.eu/en/downloads/7224/en (C.III, Air Speeds)
- https://www.easa.europa.eu/en/downloads/7224/en (C.III.7)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (« DG-500 (20m) », ajustement des 3 points)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (masse de référence)

#### DG Flugzeugbau DG-500 Elan Trainer (`dg500t`)

| Paramètre | 18 m (défaut) |
|---|---|
| Envergure | 18 m (S) |
| Surface alaire | 16,65 m² (S) |
| Winglets | non (E) |
| Masse à vide | 390 kg (E) |
| Masse maximale | 615 kg (S) |
| Pilote (min) | inconnu |
| Pilote (max) | inconnu |
| Ballast d'eau (max) | 0 kg (E) |
| Ballast de queue (max) | inconnu |
| Centrage avant | 185 mm (S) |
| Centrage arrière | 480 mm (S) |
| VNE | 270 km/h (S) |
| VA | 205 km/h (S) |
| VT (remorquage avion) | 205 km/h (S) |
| VW (treuil) | 140 km/h (S) |
| Finesse maximale | 40  (E) |
| Vitesse de finesse max | inconnu |
| Chute minimale | 0,65 m/s (E) |
| Vitesse de chute mini | inconnu |
| Décrochage | inconnu |
| Masse de la polaire | inconnu |

Repère de centrage : bord d'attaque de l'aile à l'emplanture (TCDS EASA.A.233).

Réserves : Chute mini et masse à vide estimées ; Plan d'aile estimé.

Modèle 3D : `assets/models/planeurs/dg500_trainer.glb`. Sources citées :
- https://www.easa.europa.eu/en/downloads/7224/en (B.III.2 : « fixed or optional retractable central landing gear » ; version fixe retenue)
- https://www.easa.europa.eu/en/downloads/7224/en (B.III.2 ne décrit que des aérofreins, aucun volet)
- https://www.easa.europa.eu/en/downloads/7224/en (B.III.2 : airbrakes on upper wing surface)
- https://www.easa.europa.eu/en/downloads/7224/en (B.III.2 ne cite aucun réservoir d'eau)
- https://www.easa.europa.eu/en/downloads/7224/en (planeur pur)
- https://www.easa.europa.eu/en/downloads/7224/en (crochet de nez)
- https://www.easa.europa.eu/en/downloads/7224/en (crochet de centre de gravité)
- https://www.easa.europa.eu/en/downloads/7224/en (B.III.4)
- https://www.easa.europa.eu/en/downloads/7224/en (B.III.2 : ni volets ni winglets mentionnés)
- ordre de grandeur : aucune pesée constructeur retrouvée
- https://www.easa.europa.eu/en/downloads/7224/en (B.III.9)
- aucun réservoir publié
- https://www.easa.europa.eu/en/downloads/7224/en (B.III, centrage)
- https://www.easa.europa.eu/en/downloads/7224/en (B.III, Air Speeds)
- https://www.easa.europa.eu/en/downloads/7224/en (B.III.7)
- https://en.wikipedia.org/wiki/Glaser-Dirks_DG-500 (finesse max 40 à 109 km/h)
- aucune valeur publiée retrouvée : prise égale à celle de l'ASK 21

#### Schempp-Hirth Discus-2c (`discus2c`)

| Paramètre | 18 m (défaut) | 15 m |
|---|---|---|
| Envergure | 18 m (S) | 15 m (S) |
| Surface alaire | 11,39 m² (S) | 10,58 m² (S) |
| Winglets | oui (S) | oui (S) |
| Masse à vide | 275 kg (S) | 265 kg (S) |
| Masse maximale | 565 kg (S) | 525 kg (S) |
| Pilote (min) | inconnu | inconnu |
| Pilote (max) | inconnu | inconnu |
| Ballast d'eau (max) | 208 kg (E) | inconnu |
| Ballast de queue (max) | inconnu | inconnu |
| Centrage avant | 280 mm (S) | 280 mm (S) |
| Centrage arrière | 420 mm (S) | 420 mm (S) |
| VNE | 280 km/h (S) | 280 km/h (S) |
| VA | 190 km/h (S) | 190 km/h (S) |
| VT (remorquage avion) | 180 km/h (S) | 180 km/h (S) |
| VW (treuil) | 150 km/h (S) | 150 km/h (S) |
| Finesse maximale | 48,7  (E) | inconnu |
| Vitesse de finesse max | 100 km/h (E) | inconnu |
| Chute minimale | 0,53 m/s (E) | inconnu |
| Vitesse de chute mini | 85 km/h (E) | inconnu |
| Décrochage | inconnu | inconnu |
| Masse de la polaire | 377 kg (E) | inconnu |

Repère de centrage : bord d'attaque de la nervure d'emplanture intérieure (TCDS EASA.A.049, E.III.10).

Réserves : Polaire 18 m estimée non validée en vol d'essai.

Modèle 3D : `assets/models/planeurs/discus2c.glb`. Sources citées :
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.2, p. 30 : retractable main wheel with brake)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.2, p. 30 : aérofreins d'extrados seulement, aucun volet décrit)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.2, p. 30 : Schempp-Hirth type airbrakes on upper wing surface)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.2, p. 30 : water ballast tanks in wing)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.2, p. 30 : water ballast tank in fin, on request)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.2, p. 30 : sailplane ; le Discus-2cT et le 2c FES relèvent d'une autre fiche, EASA.A.050)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.5, p. 31 : crochet de nez E 85)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.5, p. 31 : crochet de sécurité Europa G 88)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.4, p. 31)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.2, p. 30 : bouts d'aile avec winglets) ; brochure : winglets Maughmer
- https://www.schempp-hirth.com/fileadmin/schempp-hirth/Resources/Documents/Prospekte/Discus-2c.pdf (Technical Data : environ 275 kg)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.9, p. 32)
- https://www.dlr.de/en/research-and-transfer/research-infrastructure/research-aircraft-fleet/discus-2c-dlr (exemplaire du DLR en 18 m : water ballast 208 litres)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.10, p. 32)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.8, p. 32)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.7, p. 31)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.8, p. 32 : remorquage par avion ; ordre de lecture des valeurs VNE, VRA, VT, VW, VLO)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.8, p. 32 : treuil ; ordre de lecture des valeurs VNE, VRA, VT, VW, VLO)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (polaire « Discus 2c (18m) », 377 kg ; ajustement quadratique des 3 points ; XCSoar GPL-2.0-or-later, identique chez LK8000)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (polaire « Discus 2c (18m) », 377 kg ; ajustement quadratique : 48,7 à 100 km/h ; XCSoar GPL-2.0-or-later)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (polaire « Discus 2c (18m) », 377 kg ; ajustement quadratique ; XCSoar GPL-2.0-or-later)
- https://github.com/XCSoar/XCSoar/blob/master/src/Polar/PolarStore.cpp (masse de référence de la polaire « Discus 2c (18m) » ; XCSoar GPL-2.0-or-later)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.2, p. 30 : bouts d'aile 15 m optionnels avec winglets)
- https://www.schempp-hirth.com/fileadmin/schempp-hirth/Resources/Documents/Prospekte/Discus-2c.pdf (Technical Data : environ 265 kg)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.8, p. 32 : remorquage par avion)
- https://www.easa.europa.eu/sites/default/files/dfu/EASA_TCDS_A_049_Schempp-Hirth_Discus_a_issue_03.pdf (E.III.8, p. 32 : treuil)

#### Robin DR400-180R Remorqueur (`dr400_180r`)

| Paramètre | 8,72 m (défaut) |
|---|---|
| Envergure | 8,72 m (S) |
| Surface alaire | 13,6 m² (S) |
| Winglets | inconnu |
| Masse à vide | 592 kg (E) |
| Masse maximale | 1000 kg (S) |
| Pilote (min) | inconnu |
| Pilote (max) | inconnu |
| Ballast d'eau (max) | 0 kg (E) |
| Ballast de queue (max) | 0 kg (E) |
| Centrage avant | 205 mm (S) |
| Centrage arrière | 564 mm (S) |
| VNE | 308 km/h (S) |
| VA | 215 km/h (S) |
| VT (remorquage avion) | inconnu |
| VW (treuil) | inconnu |
| Finesse maximale | inconnu |
| Vitesse de finesse max | inconnu |
| Chute minimale | inconnu |
| Vitesse de chute mini | inconnu |
| Décrochage | inconnu |
| Masse de la polaire | inconnu |

Repère de centrage : bord d'attaque de la partie rectangulaire de l'aile (TCDS EASA.A.367, AA.III.14).

Réserves : Coefficients dynamiques Lycoming O-360 / hélice estimés ; Masse à vide certifiée du 180R non publiée (592 kg = estimation) ; Charges utiles des sièges et polaire non applicables ou non publiées.

Modèle 3D : `assets/models/remorqueur/dr400_180r.glb`. Sources citées :
- https://www.easa.europa.eu/en/downloads/7170/en (AA.III.2, p. 111 : fixed tricycle landing gear)
- https://www.easa.europa.eu/en/downloads/7170/en (AA.III.21, p. 114 : 1er cran 15°, 2e cran 60°)
- https://www.easa.europa.eu/en/downloads/7170/en (AA.III : aucun aérofrein décrit)
- https://www.easa.europa.eu/en/downloads/7170/en (aucun ballast décrit pour cet avion)
- https://www.easa.europa.eu/en/downloads/7170/en (aucun lest de queue décrit)
- https://www.easa.europa.eu/en/downloads/7170/en (AA.III.5, p. 112 : Lycoming O-360-A3A ou O-360-A1P)
- https://www.easa.europa.eu/en/downloads/7170/en (AA.III.4, p. 112)
- https://en.wikipedia.org/wiki/Robin_DR400 (tableau comparatif « Remo 180 » ; valeur certifiée non publiée par l'EASA ni par Robin)
- https://www.easa.europa.eu/en/downloads/7170/en (AA.III.12, p. 113 : catégorie Normale)
- aucun ballast (voir capacité water_ballast)
- aucun lest de queue (voir capacité tail_ballast)
- https://www.easa.europa.eu/en/downloads/7170/en (AA.III.13, p. 113 : limite avant à 750 kg ; 428 mm à 1000 kg)
- https://www.easa.europa.eu/en/downloads/7170/en (AA.III.13, p. 113 : limite arrière à 1000 kg)
- https://www.easa.europa.eu/en/downloads/7170/en (AA.III.9, p. 113)


---


## 2. Remorqueurs (`fg-vol::tug`)

| Identifiant | Maillage 3D | Puissance & masses | Montée en remorquage | Modèle de vol remorqueur |
|---|---|---|---|---|
| **Aerospool WT-9 Dynamic** (`wt9`) | Aucun maillage dans l'arbre (`wt9_dynamic.ac`, licence non vérifiée, n'y figure plus) : repli procédural **`[PROTOTYPE 3D]`** | **`Estime`** (`100 ch`, `305/600 kg`) | **`Estime`** (bilan puissance) | Cinématique IA + bilan énergie (**pas encore 6 DDL** -> `NG-14`) |
| **DR400/180R** (`dr400_180r`) | `assets/models/remorqueur/dr400_180r.glb` (Blender paramétrique, CC0-1.0) ; identité et capacités dans le manifeste (section 1) | Manifeste : **`Constructeur`** partiel (TCDS EASA.A.367) | **`Estime`** (recalé si taux publié) | Cinématique IA + bilan énergie (**pas encore 6 DDL** -> `NG-14`) |
| **Rallye Commodore 180 / 150**, **Pawnee**, **Super Cub**, **Wilga**, **Husky**, **Do 27** | Repli procédural **`[PROTOTYPE 3D]`** | Sources mixtes **`Fait`** (Wikipedia/Jane's) et **`Estimation`** | **`Estime`** (recalé si taux publié) | Cinématique IA + bilan énergie (**pas encore 6 DDL** -> `NG-14`) |

---

## 3. Systèmes, câbles, atmosphère et formation

| Sous-système | Fichier | Fidélité actuelle | Réserves explicites |
|---|---|---|---|
| **Câble de remorquage** | `fg-vol/src/cable.rs` | **`Estime`** (60 m, EA 100 kN, maillon faible 6 kN) | Aucun relevé de tension réel de club (`Q4/Q5`) |
| **Aérodromes & pistes** | `assets/carte/{aerodromes,pistes_fr}.csv` | **`Estime`** (`OurAirports`, 57 terrains, 47 pistes) | Liste non vérifiée SIA / FFVP |
| **Relief, photos & bâti** | `ign_stream.rs`, `fg-zone` | **`Mesure`** (`IGN RGE ALTI 5m`, `BD ORTHO`, `BD TOPO`) | Toits et géométries de façades simplifiés |
| **Climat & ascendances** | `fg-atmo` | **`Mesure`** (`ERA5` 30 ans) + **`Estime`** (`Allen 2006`) | Sans CFD temps réel ni onde vérifiée sur trace IGC |
| **Seuils de formation remorqueur** | `fg-sim/src/training.rs` | **`Inconnu` / `Estime`** | Seuils d'essai explicitement non homologués ni relus par instructeurs |
| **Cadrans cockpit** | `cockpit_dials.rs` | **`Estime`** (Winter ASI/vario/altimètre/bille/compas) | Graduations et étalonnages détaillés à valider (`NG-13`) |
