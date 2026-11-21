# flight-glider — règles du projet

- Simulateur de vol à voile next-gen (concurrent de Condor 2/3). Phase 0 → 1 : les ADR 0002–0004 sont **proposés** (PR #1, à valider par Mathis) ; sur demande de Mathis (21/11), un socle de code Rust a été posé avant cette validation. Il suit les propositions et reste réversible : si Mathis décide autrement, le code change, pas l'inverse.
- Pile : workspace Cargo `crates/fg-*`. Cœur sans fenêtre (`fg-base`, `fg-zone`, `fg-atmo`, `fg-vol`, `fg-sim`, `fg-avionique`, `fg-es`) testable sans carte graphique ; **seul `fg-rendu` dépend de Bevy** (`=0.20.1`). Tests : `cargo test -j 2 -p fg-base -p fg-zone -p fg-atmo -p fg-vol -p fg-sim -p fg-avionique -p fg-es` (ne compile pas Bevy). Compiler `fg-rendu` demande beaucoup de mémoire (Bevy) : `-j 2`, fermer les autres applications.
- Le modèle de vol (`fg-vol`) est **provisoire** (point-masse énergétique) ; le planeur affiché est un substitut, pas un modèle réel ; le terrain est un terrain d'essai, pas Lyon. Aucun de ces trois points ne doit être présenté comme définitif.
- Localiser le code avec Cortex d'abord (`cortex find "<question>" -p FlightGlider`) ; index : `cortex index <chemin du dépôt> --name FlightGlider` (déjà fait, se met à jour tout seul).
- Profil du mod : `.claude/ateliers.json` (à compléter avec la pile choisie). Outils de la machine : `_agents/outils.md`.
- Agents : Opus décide, Sonnet orchestre, Haiku exécute ; Codex (Terra/Luna/Sol) et Gemini en renfort. Fichiers de travail dans `_agents/<sujet>/`, jamais commités.
- Toute affirmation physique ou aérodynamique chiffrée cite sa source ou sa mesure ; on valide le simulateur contre des vols réels (traces IGC).
- Pas d'identifiant ni de jeton dans le dépôt.
