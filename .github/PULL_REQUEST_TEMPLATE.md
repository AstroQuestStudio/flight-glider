## Résumé

- Chantier concerné (`NG-xx` ou `Rxx`) :
- Changements principaux :

## Vérifications effectuées

- [ ] `python tools/audit_assets.py --check` (0 quarantaine)
- [ ] `python tools/validate_aircraft.py`
- [ ] `cargo test -j 2 --workspace --exclude fg-rendu`
- [ ] `cargo test -j 2 -p fg-rendu --bin fg-rendu`
- [ ] Si physique ou rendu modifiés : mesures / comparaisons jointes

## Provenance et droits

- Aucun asset sans licence vérifiée ni fichier propriétaire ou IA sans provenance archivée.
- En contribuant à ce dépôt, j'accepte la publication de ma contribution sous `GPL-3.0-or-later` (`DCO` / `CONTRIBUTING.md`).
