# 15 — Sons des variomètres sonores de planeur

Date de la recherche : 2026-11-30. Pages lues en entier (pas seulement les extraits des moteurs de recherche).
Légende : **[Fait]** = lu sur la page citée ; **[Annonce]** = forum, faible confiance (aucune donnée de ce type retenue) ; **MANQUE** = introuvable ou non vérifié.

## Limites de la recherche

- Les moteurs de recherche (Bing HTML) ne renvoient que du bruit de navigation : toutes les sources ont été prises sur les sites constructeurs ou sur GitHub.
- **Cambridge Aero** : `cambridge-aero.com` (et `www.`, `http://`) renvoie une boucle de redirection 301 vers lui-même, même avec cookies et User-Agent de navigateur. Aucun manuel 302 lu. Accès bloqué depuis cet environnement.
- **Winter** : `winter-instruments.de` répond 403. Aucune page lue.
- **Zander/SDI, Flarm/Butterfly/Air Avionics, planeurs, sons libres** : non recherchés dans ce lot (voir « Reste à faire »).
- **Erreur de source à signaler** : `borgelt.com` est un cabinet d'avocats, pas le fabricant. Le fabricant des B40/B50 est `borgeltinstruments.com`.

## 1. Tableau par instrument

| Instrument | Type de son | Plage Hz montée / descente | Cadence des bips | Son de descente | Volume / bande morte | Speed-to-fly (« directeur ») | Sources |
|---|---|---|---|---|---|---|---|
| **LXNAV V7** | Ondes sinus, triangle ou harmoniques au choix [Fait] ; modes « Linear positive », « Linear negative », « Linear », « Digital positive/negative », « Linear positive only », « Digital positive only » [Fait] | « Freq at 0 % », « Freq at +100 % », « Freq at −100 % » réglables [Fait] ; **valeurs par défaut MANQUE** | Ton interrompu quelques ms en montée (mode positif) [Fait] ; pas de cadence chiffrée MANQUE | Oui : ton linéaire non interrompu en négatif [Fait] | Curseur « Vario Volume » [Fait] ; **bande morte** du mode directeur par défaut ±1 m/s [Fait] | Mode « SC » : modes « SC positive », « SC negative », « SC », « SC mixed », « SC Netto » [Fait] ; le sens (plus vite / moins vite) de chaque tonalité **MANQUE** | [V7 FR] |
| **LXNAV 80xx / 90xx** (S80/S100 : même famille de logiciel, S80 non détaillé) | Modes « Linear positive » (défaut), « Linear negative », « Linear », « Digital positive/negative », « Linear positive only », « Digital positive only » [Fait] | Fréquence liée linéairement à la valeur de montée ; **chiffres MANQUE** | En montée : ton interrompu, la cadence des coupures augmente avec la fréquence [Fait] | Oui : ton continu à zéro et en descente, fréquence qui baisse linéairement [Fait] | Volume vario et **volume SC séparés** (volume SC accessible seulement avec variomètre plus récent que V5) [Fait] | Modes SC : « SC positive », « SC negative », « SC » (continu), « SC Mixed » (positif relatif = ton vario, négatif = SC) [Fait] | [LX80xx/90xx DE] |
| **LXNAV S80 (guide rapide)** | Non décrit | — | — | — | — | — | [S80 QRG] MANQUE détail |
| **LXNAV V8 / V9 (installation)** | Non décrit (seulement la sortie audio jack) | MANQUE | MANQUE | MANQUE | MANQUE | MANQUE | [V8 install], [V9 install] |
| **Cambridge 302 / 302A / 302-DVA** | **MANQUE** (accès bloqué) | MANQUE | MANQUE | MANQUE | MANQUE | MANQUE | — |
| **Winter (aileron / pneumatique)** | **MANQUE** (accès 403) — pas de son attendu par construction, non vérifié | — | — | — | — | — | — |
| **Borgelt B50** | Ton haché (« chopped rising tone ») en montée, saturé à 15 kt ; ton plein en descente, qui devient des « clics » au-delà de 5 kt de sink [Fait] | MANQUE (aucune fréquence dans le manuel) | Non chiffrée (« chopped ») — MANQUE | Oui : ton plein, « clics » au-delà de −5 kt [Fait] | Bouton « Volume » [Fait] ; bande morte STF élargie avec la vitesse, réglable par trimpot interne [Fait] | Mode croisière : « fly faster » = tons alternés **rapidement**, « fly slower » = tons alternés **lentement** [Fait] ; bascule auto en montée quand le variomètre relatif dépasse le STF [Fait] | [B50 manuel] |
| **Borgelt B40** | « Vario/audio/averager » ; détail sonore non décrit sur la fiche | MANQUE | MANQUE | MANQUE | MANQUE | MANQUE | [B40 fiche] |
| **Naviter Oudie / LX1600 (tonalité)** | Styles : « Lin/neg », « Lin/pos » (défaut), « Linear », « Dig/neg », « Dig/pos », « Digital » ; mode SC : « SC pos », « SC neg », « SC » (continu) [Fait] | « Min freq » = fréquence à −10 m/s ; « Null freq » = fréquence à 0 ; « Max freq » = fréquence à +10 m/s [Fait] ; **valeurs MANQUE** | Interruption en montée (« Lin/pos » : interrompu aux valeurs positives) ; cadence chiffrée MANQUE | Selon style : « Lin/pos » = ton continu en négatif [Fait] ; « Linear » = pas d'interruption | « Vol H » / « Vol L » pour le ton SC [Fait] ; « TAB » = bande silencieuse autour de zéro, exemple 1 m/s [Fait] | Modes de bascule : externe, « im Kurbeln » (en virage), automatique à la vitesse [Fait] ; ton SC « SC pos » pulsé pour valeurs positives, « SC » continu pour éviter la confusion avec le vario [Fait] | [Oudie DE] |
| **Zander / SDI** | **MANQUE** (non recherché) | — | — | — | — | — | — |
| **XCSoar** (logiciel, voir §2) | Sinus, synthétisé par table de sinus (pas d'échantillon) [Fait, code] | Défaut : **200 Hz** (−5 m/s), **500 Hz** (0), **1500 Hz** (+5 m/s) [Fait, code] | Montée : période de **600 ms** à 0 m/s à **150 ms** à +5 m/s [Fait, code] ; silence = 1/3 de la période [Fait, code] | Oui : ton continu, fréquence qui baisse linéairement [Fait, code] | Volume par défaut **80** [Fait, code] ; bande morte désactivée par défaut, −0,3 à +0,1 m/s [Fait, code] | Vitesse : bande calme ±2 m/s, puis pseudo-variomètre −signe(e)·√|e| borné ±5 [Fait, code] ; sens : ton grave continu = accélérer | [XCSoar code], [XCSoar manuel] |
| **Flarm / Butterfly / Air Avionics** | **MANQUE** (non recherché) | — | — | — | — | — | — |
| **SeeYou Navigator** | Le manuel FR ne décrit aucun son de variomètre (recherche « Hz », « bip », « tonalité », « bande morte » sans résultat) [Fait, grep] | MANQUE | MANQUE | MANQUE | MANQUE | MANQUE | [SeeYou FR] |

## 2. Paramètres publiés et formules

### XCSoar (code source lu, branche master)

Fichiers : `src/Audio/VarioSynthesiser.hpp`, `VarioSynthesiser.cpp`, `VarioSettings.cpp`, `VarioAudioValue.cpp`. Licence : GPL-2.0-or-later (en-tête des fichiers). Les valeurs sont celles du code au moment de la lecture ; elles peuvent changer.

- Vitesse verticale bornée à ±5 m/s (`min_vario = -500`, `max_vario = 500` en cm/s).
- Fréquence, avec f0 = 500 Hz, fmin = 200 Hz, fmax = 1500 Hz :
  - v > 0 : **f = f0 + v · (fmax − f0) / 5**
  - v < 0 : **f = f0 − |v| · (f0 − fmin) / 5**
- Période en montée (secondes, v en m/s) : **T = 0,150 + (5 − v) · (0,600 − 0,150) / 5** = 150 ms + 90 ms · (5 − v). Silence = T/3, audible = 2T/3.
- En descente (v ≤ 0) : ton continu, sans silence.
- Bande morte (désactivée par défaut) : silence si −0,30 ≤ v ≤ +0,10 m/s.
- Mode speed-to-fly (`VarioAudioValue.cpp`) : e = vitesse cible − vitesse actuelle. Silence si |e| ≤ 2 m/s. Sinon le signal est **−signe(e) · √|e|**, borné à ±5. Un signe négatif donne un ton grave continu (« accélérer »), un signe positif donne un ton pulsé (« ralentir »).
- Réglages (`VarioSettings.cpp`) : volume 80, fréquences et périodes ci-dessus.

Manuel utilisateur (`doc/manual/en/ch11_configuration.tex`, section « Setup / Audio ») : Master Volume, Audio Vario (on/off), Vario Volume, Mode switching (manuel, ou automatique entre vario en virage et STF en croisière), Enable Deadband, Min/Zero/Max Frequency, Deadband min/max lift. Aucun son de descente distinct n'est décrit dans le manuel, seulement dans le code.

Fichiers audio du dépôt (`Data/sound/`) : `beep_bweep.wav`, `beep_clear.wav`, `beep_drip.wav`, `above.wav`, `below.wav`, `airspace_*.wav`, `number_*.wav`, etc. Aucun ne semble être le son du variomètre : le son de vario est synthétisé. [Fait, listing GitHub API]

### LXNAV V7 (manuel FR, v3.00, 2013)

- Dead band (mode directeur) : valeur par défaut ±1 m/s (§ 5.3.4.8). [Fait]
- Filtre du vario sonore : constante de temps de 0,1 à 5 s (§ 5.3.4.2). [Fait] Défaut non lu.
- Fréquences : « Freq at 0 % », « Freq at +100 % », « Freq at −100 % » (§ 5.3.5.1). [Fait] Valeurs : **MANQUE**.

### LXNAV 80xx / 90xx (manuel DE, V9.0x, décembre 2022)

- Sections 3.8 et 3.8.1 : modes vario et SC ci-dessus. [Fait]
- Défaut du mode vario et du mode SC : **non indiqué** dans ces pages (le défaut « Lin/pos » cité plus haut vient du manuel Oudie, pas de celui-ci).
- Filtre du vario sonore : 0,1 à 5 s, **défaut 1,5 s**, indépendant de l'aiguille (section « Vario sound filter ») [Fait].
- Chiffres de fréquence et de cadence : **MANQUE** dans ces pages.

### Naviter Oudie (manuel DE)

- Section 8.24 « LX1600 Ton » : mapping des fréquences à −10, 0 et +10 m/s (« Min freq », « Null freq », « Max freq »). [Fait] Valeurs : **MANQUE**.
- Note : ce réglage concerne le LX1600 relié à l'Oudie, pas le son de l'Oudie lui-même.

### Borgelt B50 (manuel PDF)

- « Explanation of Audio » : montée = ton haché saturant à 15 kt ; descente = ton plein, clics au-delà de −5 kt ; croisière = « fly faster » (alternance rapide) / « fly slower » (alternance lente). [Fait]
- Bande silencieuse : réglable par trimpot (sens horaire = plus étroite). [Fait]

## 3. Planeurs courants (vario électrique avec son ou pneumatique)

**MANQUE.** Non recherché dans ce lot. Aucune donnée sur ASK 21, ASK 13, Twin Astir, Discus, LS4, ASW 28, Ventus, ASH 31 n'a été lue.

## 4. Enregistrements audio libres de droits

**MANQUE.** Non recherché. Aucun téléchargement effectué. Piste à creuser : recréer le son à partir des formules XCSoar (GPL-2.0-or-later) plutôt que chercher un enregistrement. Pour les vidéos YouTube, à citer en lien seulement, sans téléchargement.

## 5. Sources (URL lues)

- XCSoar, `VarioSynthesiser.hpp` : https://raw.githubusercontent.com/XCSoar/XCSoar/master/src/Audio/VarioSynthesiser.hpp
- XCSoar, `VarioSynthesiser.cpp` : https://raw.githubusercontent.com/XCSoar/XCSoar/master/src/Audio/VarioSynthesiser.cpp
- XCSoar, `VarioSettings.cpp` : https://raw.githubusercontent.com/XCSoar/XCSoar/master/src/Audio/VarioSettings.cpp
- XCSoar, `VarioAudioValue.cpp` : https://raw.githubusercontent.com/XCSoar/XCSoar/master/src/Audio/VarioAudioValue.cpp
- XCSoar, manuel (config. audio) : https://raw.githubusercontent.com/XCSoar/XCSoar/master/doc/manual/en/ch11_configuration.tex
- LXNAV V7 (FR) : https://gliding.lxnav.com/wp-content/uploads/manuals/LXV7ManuelFrenchVer0300.pdf
- LXNAV 80xx/90xx (DE) : https://gliding.lxnav.com/wp-content/uploads/manuals/LX90xx-80xxUserManualGermanVer090xr51.pdf
- LXNAV S80 QRG : https://gliding.lxnav.com/wp-content/uploads/manuals/LXS80QuickReferenceEnglishVer0100.pdf
- LXNAV V9 install : https://gliding.lxnav.com/wp-content/uploads/manuals/LXV9InstallationManualEnglishVer0200.pdf
- LXNAV V8 install : https://gliding.lxnav.com/wp-content/uploads/manuals/LXV80InstallationManualEnglishVer0500rev2.pdf
- Naviter Oudie (DE) : https://downloads.naviter.com/docs/oudie_de.pdf
- Naviter SeeYou (FR) : https://downloads.naviter.com/docs/seeyou_fr.pdf
- Borgelt B50 (manuel) : http://www.borgeltinstruments.com/B50man.pdf (lien depuis https://www.borgeltinstruments.com/?page_id=182)
- Borgelt B40 (fiche) : https://www.borgeltinstruments.com/?page_id=180

## Écoute : export WAV et analyse (01/12)
`cargo run -p fg-avionique --example exporter_vario` écrit un WAV par profil et par style de son de vitesse (`fg_avionique::wav::wav_bytes`, testé). Analyse spectrale des fichiers (voir README, image 62) : les fréquences et cadences sont celles de la spécification. Ce que cela **ne** prouve **pas** : l'agrément, la fidélité aux vrais instruments, l'équilibre des niveaux ; ces points demandent une **écoute humaine** des fichiers générés (une minute par fichier) et, pour la fidélité, des enregistrements d'appareils réels.

## Reste à faire

1. Cambridge 302/302A/302-DVA : accès à trouver (autre domaine, ou manuel PDF hébergé ailleurs).
2. Winter : pages produit sans 403 (ou documentation d'un revendeur).
3. Zander/SDI, Flarm/Butterfly/Air Avionics, Borgelt B800, LXNAV S100 : non traités.
4. Valeurs par défaut LXNAV (fréquences, cadence) : chercher une version du manuel avec les tableaux, ou une mesure sur appareil.
5. Planeurs courants (§3) et enregistrements libres (§4) : non traités.

## Implémentation (`crates/fg-avionique/src/audio.rs`)

Ajoutée le 2026-11-30. Principe : tout ce qui vient d'une source lue est repris tel quel et figé par un test ; tout ce qui manque est choisi « plausible », marqué **NON VÉRIFIÉ** dans la documentation de la constante, et réglable.

### API

- `VarioProfile` : `Generic` (réglage maison), `XcSoar`, `Lxnav`, `Borgelt`, `None` (pneumatique). `parse` accepte `lxnav` et `borgelt` en plus des noms existants.
- `VarioSpec` : vario d'un planeur (`profile`, `volume` 0–1, `filter_s` 0,1–5 s, `deadband`, `lxnav: LxnavTuning`, `stf: Option<StfStyle>`). `VarioSpec::pneumatic()` = silence. `VarioVoice::with_spec` ; `with_profile` donne les réglages d'usine du profil et reste identique à l'ancien comportement pour `Generic` et `XcSoar`.
- Son de vitesse à adopter : `stf_cue(cible, actuelle) -> StfCue` (`Silence`, `Faster`, `Slower`), `stf_cue_with_band`, `StfVoice` (styles `StfStyle::XcSoar` et `StfStyle::Borgelt`), `StfVoice::from_spec`.
- Toute entrée non finie (NaN, infini) donne un signal fini borné à [−1, 1] ; une cadence d'échantillonnage invalide donne le silence.

### Tiré de sources (figé par des tests)

| Élément | Source |
|---|---|
| XCSoar : 200 / 500 / 1 500 Hz à −5 / 0 / +5 m/s, période 600 ms à 150 ms, silence = 1/3 de la période, ton continu en descente | code XCSoar (§2) |
| XCSoar : bande morte −0,30 à +0,10 m/s, **désactivée** par défaut | code XCSoar |
| STF XCSoar : bande calme ±2 m/s, pseudo-variomètre −signe(e)·√\|e\| borné ±5, négatif = grave continu = accélérer, positif = pulsé = ralentir | `VarioAudioValue.cpp` |
| LXNAV « Linear positive » : ton interrompu en montée, cadence des coupures croissant avec la fréquence ; continu à zéro et en descente, fréquence linéaire ; trois fréquences réglables (0 %, +100 %, −100 %) | manuels V7 FR et 80xx/90xx DE |
| LXNAV : filtre du vario sonore 0,1 à 5 s, défaut 1,5 s | manuel 80xx/90xx DE |
| LXNAV : interruption de « quelques ms » | manuel V7 FR (formulé ainsi) |
| Borgelt : ton haché en montée saturant à 15 kt (≈ 7,72 m/s) ; ton plein en descente, clics au-delà de −5 kt (≈ −2,57 m/s) | manuel B50 |
| STF Borgelt : alternance rapide = « fly faster », lente = « fly slower » | manuel B50 |

### NON VÉRIFIÉ (choisi plausible, réglable, à valider avec des pilotes ou un manuel plus complet)

- LXNAV : fréquences par défaut (600 Hz à 0 %, 1 200 Hz à +100 %, 200 Hz à −100 %) ; échelle de 100 % (5 m/s, reprise de XCSoar) ; cadence des coupures (1,5 Hz juste au-dessus de 0, 8 Hz à +100 %, linéaire en vz) ; durée d'une coupure (40 ms).
- Borgelt : toutes les fréquences (haché de 600 à 1 200 Hz ; ton plein de 450 Hz à 200 Hz au seuil des clics ; clics à 150 Hz), cadence du hachage (2 à 8 Hz, rapport cyclique 50 %), cadence des clics (8/s, 15 ms chacun) ; filtre Borgelt (aucun) ; aucune bande morte par défaut (le manuel ne décrit que la bande du STF).
- STF Borgelt : hauteurs des deux tons (900 et 600 Hz) et cadences d'alternance (4 cycles/s pour « fly faster », 1 cycle/s pour « fly slower »).
- Profil `Generic` : lois inventées, inchangées.
- Forme d'onde : sinusoïde partout (XCSoar utilise une sinusoïde ; les LXNAV proposent sinus, triangle ou harmoniques, non implémentés). Enveloppe de 8 ms : choix de réglage anti-claquement, pas une mesure.
- Quel planeur a quel instrument : **aucune table planeur → vario** (§3 reste MANQUE). Le crate fournit les briques, pas l'attribution.

### Pas fait

- Modes LXNAV autres que « Linear positive » (Linear negative, Linear, Digital, SC…) : le sens des tons SC est MANQUANT ; le profil `Lxnav` n'a donc pas de STF par défaut.
- Cambridge, Winter, Zander, Flarm : aucune source lue (voir « Reste à faire »).
- Branchement dans `fg-rendu` (hors périmètre de ce lot) : `vario_audio.rs` utilise toujours `VarioVoice::with_profile` ; le STF n'est pas encore joué.
