# flight-glider (nom provisoire : Gliderium)

Simulateur de vol à voile **nouvelle génération** d'**IPSA Flight** (Lyon). Dépôt **privé**, réservé aux membres actifs de l'association.
Ambition : dépasser Condor 3 sur le terrain réel, l'atmosphère locale (climat sur 30 ans), la fidélité des planeurs, le remorquage et le ressenti de vol. Cible : Windows.

**Statut : phase 0, cadrage et décisions d'architecture. Aucun code avant les décisions écrites et validées.**

## Par où commencer
| Tu es… | Lis |
|---|---|
| Nouveau dans le projet | `BIBLE.md` (ce qui est décidé), puis `TODO.md` (ce qu'il y a à faire) |
| Développeur ou agent IA | `CONTRIBUTING.md`, puis `CLAUDE.md` |
| Physicien | `docs/recherche/` (surtout 02, 04, 06), `CONTRIBUTING.md` §Physique |
| Pressé | `docs/PLAN-ULTIME.md` (une page de verdict et d'arbitrages) |

## Dossiers
- `BIBLE.md` — référence unique des décisions, statuts et questions ouvertes
- `TODO.md` — tâches, une ligne = une branche
- `docs/00-BRIEF-PROJET.md` — vision et contraintes
- `docs/PLAN-ULTIME.md` — plan fusionné issu des analyses
- `docs/decisions/` — décisions d'architecture (ADR), une par fichier, datées ; **le code suit ces décisions**
- `docs/recherche/` — recherches sourcées (01 marché … 10 confrontation)
- `docs/sources/` — sources documentaires (Fauconnet A60, etc.)
- `docs/prompts/` — demandes d'analyse envoyées aux IA
- `assets/` — modèles, textures, données **optimisés** et leur `REGISTRE.md` (source, licence)
- `tools/` — scripts de conversion, d'import de données, de mesure
- `_agents/` — travail jetable des agents (jamais commité)

## Règles essentielles
1. Branche + demande de fusion ; **Mathis fusionne**. Rien sur `main` directement.
2. Toute valeur physique chiffrée cite sa **source** ou sa **mesure**.
3. Aucun asset sans ligne dans `assets/REGISTRE.md` ; aucun fichier brut de Fab dans le dépôt.
4. Aucun identifiant, jeton ou donnée personnelle (traces de vol de tiers sans consentement).
5. Planeurs et cockpits : d'après la réalité et des références, jamais inventés ni générés par IA.

## Licence et confidentialité
Tous droits réservés tant que la convention avec l'association n'est pas signée (voir `LICENSE`). Ne pas partager ce dépôt ni son contenu en dehors des membres actifs.
