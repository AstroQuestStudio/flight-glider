# Distribution Windows et données du premier vol

## Contenu des paquets

Le workflow Windows se déclenche sur les tags `v*`. Il construit `fg-rendu` avec le verrou Cargo, assemble les actifs versionnés, puis dépose le ZIP portable, l’installateur, les sources du même commit et les SHA-256 dans les artefacts du job. Les sources doivent accompagner les binaires lors de leur mise à disposition.

Inno Setup compile le même dossier que celui du ZIP. Il est fourni sur le runner Windows et crée une installation par utilisateur, un raccourci dans Démarrer et une désinstallation dans les paramètres Windows. La désinstallation garde les réglages graphiques et la cartographie locale. [Inventaire du runner Windows](https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-Readme.md)

## Corbas et autres terrains IGN

Pour un terrain à installer, le jeu télécharge les tuiles de relief 25 m et 5 m, les orthophotos ainsi que les bâtiments, la végétation, les plans d’eau et les cours d’eau. Les couches proviennent de la Géoplateforme IGN (Licence ouverte). L'indication avant le téléchargement est une estimation. La barre compte les fichiers entièrement reçus et validés, et le compteur d'octets affiche le trafic de la tentative en cours.

Le cache IGN et les réglages graphiques sont dans `%LOCALAPPDATA%\FlightGlider`. Avec `FG_DATA_DIR`, le jeu utilise le dossier indiqué et isole son cache et ses réglages des anciennes copies. Si le dossier utilisateur est indisponible, le jeu utilise `./data` et garde le chemin historique pour les réglages. Il importe les réglages graphiques historiques et réutilise les tuiles d’un ancien `./data/cache/<terrain>` lorsqu’il retrouve les mêmes origines et valide leur contenu. Les mosaïques manuelles `./data/mnt` et les fichiers associés restent directement utilisables.

Le client Rust utilise ureq sous MIT ou Apache-2.0 et TLS avec rustls. Quatre requêtes peuvent être actives à la fois sur un processus. Les fichiers validés survivent à une annulation ou à une fermeture. Une reprise à l’octet exige que le serveur renvoie un ETag fort et accepte la plage. L’éviction trie les sites par date du dernier usage et protège les sites ouverts dans un vol ou en cours de téléchargement. Le plafond de 80 Gio est configurable avec `FG_CACHE_MAX_MIB`. [Dépôt ureq et licences](https://github.com/algesten/ureq)

Le vol express utilise les textures déjà incluses dans le paquet. Le grand catalogue ambientCG reste optionnel. Le climat historique ERA5 est également facultatif, et le vol peut utiliser les conditions standard ou le fichier local importé. Les outils de préparation historiques restent utilisables pour leurs jeux de données spécialisés.

## Recette

Depuis le dossier des actifs, lancer le binaire avec une valeur de `FG_DATA_DIR` qui désigne un dossier vide et accessible en écriture. Choisir **Vol express**, accepter le téléchargement et vérifier que le vol démarre. Redémarrer avec le même dossier et refaire le vol avec le réseau coupé. Vérifier également l’annulation suivie d’une reprise et qu’une modification du préréglage dans **Réglages** survit au redémarrage.

Pour la recette instrumentée du dépôt, `--vol-auto` accepte les mêmes options de vol qu’un lancement classique. Si `FG_CAPTURE_TELECHARGEMENT` désigne un PNG, la recette accepte le téléchargement et capture son écran. Les arguments `--fenetre --sans-bordure --position -4000 40` doivent précéder `--vol-auto`. Les arguments du vol, dont `--capture`, suivent `--vol-auto`.
