# Fidélité de la polaire de l'ASK 21 (banc `fidelite_ask21`)

Généré par `FG_FIDELITE_ECRIRE=1 cargo test -p fg-vol --test fidelite_ask21 -- --nocapture`.

**Référence** : catalogue de polaires de XCSoar (`src/Polar/PolarStore.cpp`, GPL-2.0-or-later), entrée « ASK-21 », 468 kg : (74,1 km/h ; −0,67 m/s), (101,9 ; −0,90), (166,7 ; −2,68). L'origine de ces points n'est pas citée par XCSoar.

**Méthode** : parabole par les trois points, ramenée à 520 kg (échelle √(m₂/m₁) = 1.0541 sur vitesses et chutes) ; simulateur mesuré en vol d'équilibre (12 s de stabilisation, 10 s de moyenne) à 200 m.

**Limites** : densité de l'air à 200 m non corrigée (≈ 2 %) ; la parabole interpole trois points, ce n'est pas une mesure ; aucun vol réel n'est comparé ici.

| Vitesse réf. (km/h, 468 kg) | Vitesse simulée (km/h, 520 kg) | Chute publiée (m/s) | Chute simulée (m/s) | Écart |
|---|---|---|---|---|
| 74.1 (point publié) | 78.1 | 0.71 | 0.67 | -4.8 % |
| 85.0 | 89.6 | 0.76 | 0.73 | -4.2 % |
| 95.0 | 100.1 | 0.86 | 0.83 | -3.5 % |
| 101.9 (point publié) | 107.4 | 0.95 | 0.92 | -3.3 % |
| 120.0 | 126.5 | 1.29 | 1.24 | -3.4 % |
| 140.0 | 147.6 | 1.83 | 1.77 | -3.2 % |
| 166.7 (point publié) | 175.7 | 2.82 | 2.78 | -1.7 % |

| Grandeur | Publiée (parabole, 520 kg) | Simulée | Écart |
|---|---|---|---|
| Finesse maximale | 32.8 à 93 km/h | 34.1 à 92 km/h | +4.1 % |
| Chute minimale (m/s) | 0.70 | 0.67 | -3.9 % |

**Seuil écrit avant la mesure** : écart de chute ≤ 10 % aux trois points publiés. **Résultat** : pire écart 4.8 % → atteint.

## Décrochage (manuel de vol, sans aérofreins)

Source : manuel de vol de l'ASK 21, révision TN 4b du 12/12/2012 (alexander-schleicher.de, `210_TM04B_E_HB.pdf`) : « The speed at which the stall takes place depends on the payload », 65 km/h à 470 kg, 74 km/h à 600 kg (68 et 77 km/h aérofreins sortis).

Méthode : décélération progressive depuis 110 km/h (le manche est tiré par paliers de 0,012 par seconde tant que la vitesse ne baisse pas d'au moins 1 km/h par seconde) ; « décroché » = fraction d'écoulement attaché sous 0,5 ; vitesse indiquée déduite de la vitesse vraie et de la densité. **Limites** : le manuel donne des vitesses *indiquées*, donc avec l'erreur de position de l'anémomètre (page « Airspeed position error ») que le modèle n'a pas ; le seuil 0,5 et la vitesse de décélération sont des choix, la vitesse mesurée en dépend de quelques km/h ; la vitesse « théorique » est celle de CLmax en vol rectiligne, sans dynamique.

| Masse | Manuel | Modèle (théorique, CLmax) | Modèle (mesuré) | Écart mesuré |
|---|---|---|---|---|
| 470 kg | 65 km/h | 57.5 km/h | 60.3 km/h | -4.7 km/h |
| 600 kg | 74 km/h | 65.0 km/h | 69.3 km/h | -4.7 km/h |

**Seuil écrit avant la mesure** : écart ≤ 5 km/h aux deux masses. **Résultat** : pire écart 4.7 km/h → atteint.
