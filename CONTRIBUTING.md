# Contribuer à flight-glider

Projet développé et dirigé par **AstroQuestStudio** (objectif distribution open source `GPL-3.0-or-later`, voir [GOVERNANCE.md](GOVERNANCE.md)). Bienvenue : voici comment travailler à plusieurs, humains et agents IA, sans se marcher dessus.

## 1. Accès et provenance
Les contributeurs interviennent sur branche dédiée et Pull Request. Toute contribution doit être originale ou compatible avec la licence cible (`GPL-3.0-or-later` pour le code, licences ouvertes vérifiées pour les assets dans `assets/REGISTRE.md`). Ne partagez ni clés, ni traces de tiers sans consentement, ni assets de provenance inconnue.

## 2. Le cycle d'une contribution
1. **Prends une ligne** de `TODO.md` (ou propose-la par PR). Écris ton nom dessus pour éviter les doublons.
2. **Crée une branche** depuis `main` à jour : `type/sujet-court`, avec `type` parmi `feat`, `fix`, `docs`, `phys`, `data`, `asset`, `tools`, `chore`. Exemple : `phys/polaire-ash31`.
3. **Travaille petit** : une branche = une idée = une demande de fusion (PR) lisible en moins de 20 minutes.
4. **Ouvre la PR** avec le gabarit rempli (objet, mesures, sources, licences).
5. **Relecture** : au moins un relecteur humain autre que l'auteur ; pour le code, un second avis d'un autre agent ou modèle est bienvenu. **Mathis fusionne**, personne d'autre. Fusion « squash » pour garder `main` lisible.
6. Mets à jour `TODO.md` (case cochée) et `BIBLE.md` si une décision change, **dans la même PR**.

Jamais de poussée directe sur `main`, jamais de `--force` sur une branche partagée.

## 3. Avant le code : les décisions
Pas de code d'architecture sans ADR validé dans `docs/decisions/`. Un ADR = un fichier `NNNN-sujet.md` : contexte, options, décision, conséquences, mesures. Statut `PROPOSITION` tant que Mathis n'a pas validé.

## 4. Règles de code (Rust)
- Cible Windows ; Rust stable ; `cargo fmt` et `cargo clippy -- -D warnings` sans erreur ; `cargo test` vert.
- **Cœur de simulation** (`fg-core`, `fg-vol`, `fg-atmo`) : `f64`, aucune dépendance au moteur graphique, aucun appel système aléatoire non graine, aucune horloge murale ; pas de temps fixe ; même entrée = même sortie. Toute fonction publique a un test.
- Rendu : `f32` relatif à l'origine recentrée ; jamais de coordonnées mondiales en `f32`.
- Bevy est **épinglé** (`=0.20.1`). Toute modification du moteur : un patch = une mesure (avant/après, 3 passages, gain ≥ 10 % pour être gardé), inscrite dans le registre des patchs.
- Commentaires en français, identifiants du code en anglais ou français cohérent avec le module existant.
- Pas d'optimisation sans mesure ; pas de dépendance ajoutée sans vérifier sa licence.

## 5. Physique et données
- **Toute valeur chiffrée cite sa source ou sa mesure** (document, page, date ; ou fichier de mesure). Sinon : marque-la `NON VÉRIFIÉ`.
- Une valeur de planeur vient de documents constructeur, de plans, de mesures ou de traces IGC. Pas d'« à peu près » silencieux.
- Les tests de validation ont un seuil écrit à l'avance (par exemple finesse 56 ± 1,5 pour l'ASH 31 Mi 21 m à 540 kg) ; on ne règle pas le seuil pour que le test passe.
- Traces de vol de tiers : uniquement avec **consentement écrit** ; jamais d'aspiration de WeGlide, de thermal.kk7.ch, de Bing ou Google.
- Données ouvertes admises : IGN (Licence Ouverte 2.0), Copernicus, ERA5, ESA WorldCover. Chaque jeu de données : une ligne dans `docs/recherche/` avec sa licence.

## 6. Assets (Fab, images, modèles)
- **N'ajoute jamais un fichier brut acheté sur Fab.** On prend ce qui sert, on **optimise** (taille, format, niveaux de détail), puis on intègre le dérivé.
- Chaque asset intégré a une ligne dans `assets/REGISTRE.md` : nom, source (lien), licence, acheteur, empreinte du fichier, modifications faites.
- Vérifie la licence **avant** d'ajouter (mention « UE-Only » ou équivalent, redistribution, usage commercial). En cas de doute : n'ajoute pas, demande à Mathis.
- Planeurs et cockpits : d'après la réalité (plans, photos, relevés). L'IA d'images sert seulement aux textures, à l'identité visuelle, à l'interface et aux ambiances.
- Gros fichiers : `.gitattributes` les marque ; consulte Mathis avant d'ajouter plus de 5 Mo.

## 7. Agents IA
- Un agent travaille sur **sa propre branche** et ne fusionne jamais.
- Sa PR dit : modèle utilisé, ce qu'il a lu, ce qu'il n'a pas pu vérifier, et l'état (fini et vérifié / fini avec réserves / bloqué).
- Les fichiers de travail vont dans `_agents/<sujet>/` (ignoré par git), jamais commités.
- Un agent n'invente pas de source ni de chiffre : en cas de doute, il l'écrit.
- Aucun identifiant, jeton ni donnée personnelle envoyé à un service extérieur.

## 8. Messages de commit
Une ligne claire en français à l'impératif, préfixe par type : `phys: polaire ASH 31 Mi 21 m (source: manuel de vol p. 4)`. Le corps explique le pourquoi si ce n'est pas évident.

## 9. Sécurité du matériel (cockpit)
Aucune consigne de retour d'efforts sans arrêt d'urgence matériel, butées et limitation de couple. Toute PR qui touche au matériel est relue par un second humain.

## 10. Besoin d'aide
Pose la question dans la PR ou dans la ligne du `TODO.md`. Une question ouverte utile va dans `BIBLE.md` §8.
