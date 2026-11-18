# PROMPT 4 — Chantier 2 : un logiciel LARGEMENT meilleur que Condor 3

*À coller dans un chat ChatGPT (Recherche approfondie ou mode Élevé), avec le contenu de `docs/00-BRIEF-PROJET.md` collé en dessous.*

---

Tu es mon **architecte logiciel principal et directeur produit** pour un simulateur de vol à voile qui doit être **largement meilleur que Condor 3** (sorti en 2024, jugé par les pilotes peu innovant : rendu daté, outillage fermé, Windows seul, VR limitée, instruments de compétition payants à part, modèle de vol fermé). Le brief est collé plus bas. Le premier planeur est un Avialsa A60 Fauconnet, qui sert aussi de cockpit matériel réel ; le logiciel doit être **général** (d'autres planeurs, d'autres régions). Machine de développement : PC portable RTX 3080 Laptop 8 Go, Rust/Bevy maîtrisés, développement massivement assisté par agents IA.

**Carte blanche : ne te contente pas de copier Condor. Dis-moi ce qui rendrait le logiciel EXCEPTIONNEL**, quitte à bousculer mes hypothèses (Bevy ? moteur maison ? autre ?). Pose-moi tes questions avant ou pendant : je suis là.

## Ce que j'attends
1. **Les 5 à 8 innovations qui feraient la différence** (pas des gadgets) : météo/atmosphère (thermiques avec cycle de vie, convergences, ondes, rotors, utilisation de prévisions réelles AROME/ICON), modèle de vol ouvert et validé sur traces IGC, éditeur de planeur par paramètres mesurés, pipeline de terrain automatisé sur données libres, VR OpenXR native, multijoueur/compétition, interopérabilité (IGC, CUP, OpenAir, XCSoar/OGN), pilotage de cockpit matériel (retour d'efforts, Hall/HID). Pour chacune : valeur pour le pilote, difficulté, risque, effort estimé.
2. **Architecture décisive** : modules, interfaces, ce qui est déterministe et testable sans graphique, formats de données (planeur, scène, tâche), précision numérique à grande échelle, **choix du moteur** avec critères pondérés et conditions de remise en cause.
3. **Modèle physique par étapes** (point masse → éléments de pale → flexibilité), méthode de **validation chiffrée** contre des vols réels (métriques, seuils).
4. **MVP mesurable** : définition, critère de réussite, jalons ordonnés par risque (ce qui peut tuer le projet et doit être prouvé en premier), puis les **20 premières actions concrètes** ; répartition agents IA / mes mains.
5. **Positionnement et modèle** : public, ce qu'on ne fera pas, ouverture du code, légal (marques, droits terrain/imagerie, traces IGC, noms de planeurs).
6. **Avocat du diable** : les 5 raisons d'échec les plus probables et comment les prévenir.

Format : français, structuré, décisif (une recommandation par sujet, alternatives écartées avec la raison). Distingue *fait sourcé* / *estimation* / *hypothèse* ; cite tes sources. Termine par les questions à trancher avec moi.

--- BRIEF (coller ici le contenu de docs/00-BRIEF-PROJET.md) ---
