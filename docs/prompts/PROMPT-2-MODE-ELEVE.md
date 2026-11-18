Tu es mon **architecte principal et stratège produit** pour un projet de simulateur de vol à voile de nouvelle génération qui doit concurrencer Condor 2 et Condor 3. Le brief complet est joint plus bas. Ta mission : **raisonner à fond et trancher** — produire une architecture et une feuille de route défendables, en challengeant mes hypothèses.

Avant de conclure, **pose-moi les questions qui changent vraiment tes recommandations** (planeur à découper : échelle, type ; public ; budget ; ouverture du code ; ambitions de compétition…). Je suis là pour discuter : n'hésite pas à revenir vers moi pendant ton raisonnement. Sinon, pars du brief et affiche clairement tes hypothèses.

## Ce que j'attends
1. **Positionnement** : une proposition de valeur nette (pourquoi un pilote quitterait Condor pour nous), et ce qu'on **ne** fera **pas** pour rester focalisés.
2. **Architecture** : découpage en modules (physique du planeur, atmosphère, terrain, rendu, réseau, éditeur/outils, données), interfaces entre eux, ce qui doit être **déterministe et testable sans graphique**, formats de données (planeur, scène, tâche), stratégie de précision numérique à grande échelle.
3. **Choix du moteur** : Bevy vs wgpu maison vs Godot vs Unreal vs Unity, avec **critères pondérés**, recommandation et **conditions de remise en cause**. Tiens compte de mon profil : Rust, Bevy déjà maîtrisé, développement massivement assisté par agents IA, GPU portable à 8 Go de VRAM.
4. **Modèle physique** : niveau de fidélité recommandé par étape (de point masse + polaire à éléments de pale avec flexibilité), méthode de **calibration** à partir du planeur découpé et de traces de vol réelles, et **protocole de validation** chiffré (quelles métriques, quels seuils).
5. **Atmosphère** : approche pour des thermiques, une pente et une onde crédibles et pilotables ; compromis réalisme / coût de calcul / jouabilité ; météo réelle ou scénarisée.
6. **Plan de réalisation** : MVP défini avec un **critère de réussite mesurable** ; jalons ordonnés pour réduire le risque (qu'est-ce qui peut tuer le projet et doit être prouvé en premier ?) ; **les 10 premières actions concrètes** ; ce que des agents IA peuvent faire seuls et ce qui demande mes mains (mesures, essais en vol, décisions).
7. **Revue critique** : joue l'avocat du diable — les 5 raisons les plus probables d'échec, et comment les prévenir.

## Format
Réponse en français, structurée, décisive (une recommandation par sujet, alternatives écartées avec la raison). Distingue *fait*, *estimation*, *hypothèse*. Donne des chiffres quand tu en as et dis d'où ils viennent. Si tu t'appuies sur des sources, cite-les.

--- BRIEF DU PROJET (à coller ci-dessous : contenu de docs/00-BRIEF-PROJET.md) ---
