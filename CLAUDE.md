# flight-glider — règles du projet

- Simulateur de vol à voile next-gen (concurrent de Condor 2/3). Phase 0 : cadrage, recherche, architecture ; pas de code avant décision d'architecture écrite dans `docs/decisions/`.
- Localiser le code avec Cortex d'abord (`cortex find "<question>" -p FlightGlider`) dès qu'il y a du code ; index à créer : `cortex index C:/Users/trufa/Documents/flight-glider --name FlightGlider`.
- Profil du mod : `.claude/ateliers.json` (à compléter avec la pile choisie). Outils de la machine : `_agents/outils.md`.
- Agents : Opus décide, Sonnet orchestre, Haiku exécute ; Codex (Terra/Luna/Sol) et Gemini en renfort. Fichiers de travail dans `_agents/<sujet>/`, jamais commités.
- Toute affirmation physique ou aérodynamique chiffrée cite sa source ou sa mesure ; on valide le simulateur contre des vols réels (traces IGC).
- Pas d'identifiant ni de jeton dans le dépôt.
