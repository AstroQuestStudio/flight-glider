## Objet
<!-- Une ou deux phrases. Ligne du TODO.md concernée : -->

## Ce qui change
-

## Preuves
<!-- Tests lancés, mesures (avant / après), captures. Pour la physique : valeur, source ou mesure, seuil. -->

## Sources et licences
- [ ] Toute valeur chiffrée cite sa source ou sa mesure (ou est marquée NON VÉRIFIÉ)
- [ ] Aucun fichier brut Fab ; chaque asset ajouté a sa ligne dans `assets/REGISTRE.md`
- [ ] Aucun identifiant, jeton, ni donnée personnelle

## Contrôles
- [ ] `TODO.md` et `BIBLE.md` mis à jour si une décision change
- [ ] Code : `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` verts
- [ ] Cœur de simulation : toujours `f64`, sans dépendance au moteur, déterministe

## Si la PR vient d'un agent IA
Modèle : … · Ce qui a été lu : … · Ce qui n'a pas pu être vérifié : … · État : fini et vérifié / avec réserves / bloqué
