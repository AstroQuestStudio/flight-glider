# PROMPT 3 — Chantier 1 : le planeur et le cockpit PARFAITEMENT conçus

*À coller dans un chat ChatGPT (mode Élevé ou Recherche approfondie), avec le contenu de `docs/00-BRIEF-PROJET.md` collé en dessous. Ne pas joindre les fichiers de recherche des autres analystes.*

---

Tu es mon **ingénieur en chef cockpit et fidélité de planeur** pour un projet de simulateur de vol à voile. Le brief complet est collé plus bas. Contexte clé : j'ai acheté un **Avialsa A60 Fauconnet** (monoplace 1960, bois et toile, fuselage en tubes d'acier, 15 m, 11,7 m²) que je vais découper pour faire le **cœur d'un poste de pilotage simulateur réel**. Mon logiciel de simulation est un autre chantier ; ici je parle du **matériel et de la fidélité du planeur**.

**Objectif : que le Fauconnet (et ensuite d'autres planeurs) soit reproduit PARFAITEMENT, et que le cockpit soit le meilleur possible.** Carte blanche : challenge mes hypothèses, propose ce que je n'ai pas pensé, et pose-moi tes questions avant ou pendant (je suis là).

## Ce que j'attends
1. **Relevé parfait de la cellule AVANT découpe** : liste ordonnée et chiffrée de ce qu'il faut mesurer (géométrie, profils d'aile, vrillage, dièdre, masses, centrage, inerties, jeux et courses des commandes, efforts au manche et au palonnier, élasticité de la toile, aérofreins), avec méthode, matériel abordable, précision atteignable et ce qu'on perd à chaque étape de découpe. Peut-on le **faire voler ou le mesurer en vol** d'abord ? Comment documenter pour qu'un modèle numérique en soit tiré (CAO, scan, Blender, XFLR5/AVL) ?
2. **Modèle numérique fidèle avec peu de données** (plans introuvables) : comment reconstituer la polaire, la stabilité, la vrille, les efforts de commande ; quelles incertitudes restent et comment les réduire.
3. **Design du cockpit réel** : ce qu'on garde (fuselage seul ? timonerie ?), architecture mécanique, capteurs (effet Hall, résolution, fréquence), électronique (Arduino/MobiFlight/HID, latence, calibration), **retour d'efforts** (moteurs, ressorts, couple, modèle de charge des gouvernes), bass shakers (que faire vibrer, d'après quels signaux), instruments (vario, altimètre, badin… réels ou affichés), verrière, écran/VR, sécurité, coût par option (économique / ambitieux / « parfait »).
4. **Reproductibilité** : comment faire de ce relevé une **méthode** pour ajouter d'autres planeurs (même sans plans) et un format de données de planeur.
5. **Plan d'action** : les 15 premières actions concrètes, ce que des agents IA peuvent faire seuls, ce qui demande mes mains, ordre pour réduire le risque (ce qui est irréversible en premier : la découpe).
6. **Avocat du diable** : les 5 raisons d'échec les plus probables et la prévention.

Format : français, structuré, décisif, avec chiffres sourcés. Distingue *fait sourcé* / *estimation* / *hypothèse*. Termine par les questions que tu dois me poser.

--- BRIEF (coller ici le contenu de docs/00-BRIEF-PROJET.md) ---
