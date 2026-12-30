"""Contrat du banc de forêt en caméra fixe. Les compteurs viennent de `crates/fg-rendu/src/foret_preuve.rs`.

Complément de bench_herbe_ab.verifier. Ici on vérifie la présence de commandes
de dessin et la parité des scènes. L'aspect de l'image exige un contrôle séparé.
"""
import argparse
import json
from pathlib import Path


def verifier_rapport(d):
    if not isinstance(d, dict) or not isinstance(d.get("frames"), dict):
        raise ValueError("Rapport ou statistiques absents")
    p = d.get("forest_proof")
    if not isinstance(p, dict) or p.get("schema") != "fg.forest.1":
        raise ValueError("Preuve de rendu de forêt absente ou inconnue")

    def entier(key, mini=0):
        v = p.get(key)
        if type(v) is not int or v < mini:
            raise ValueError(f"{key} absent ou invalide")
        return v

    if p.get("timed_out") is not False:
        raise ValueError("Attente sans succès confirmé")
    if entier("ready_frame") + 60 > entier("first_sample"):
        raise ValueError("Il faut 60 images stables avant la première mesure")
    count = d["frames"].get("count")
    if type(count) is not int or count < 100:
        raise ValueError("Série trop courte")
    if entier("last_sample") - entier("first_sample") + 1 != count:
        raise ValueError("Fenêtre de mesure incohérente")
    if entier("sampled_frames") != count or entier("frames_with_draws") != count:
        raise ValueError("Images sans preuve de dessin")
    if entier("unready_frames") or entier("skipped_draws"):
        raise ValueError("Scène instable ou commande sautée")
    lo = entier("min_instances", 1)
    hi = entier("max_instances", 1)
    if lo > hi:
        raise ValueError("Bornes de population inversées")
    keys = ("input_id", "view_id", "population_id")
    for k in keys:
        if not isinstance(p.get(k), str) or not p[k].strip():
            raise ValueError(f"{k} manquant")
    return tuple(p[k] for k in keys), lo, hi


def verifier_paire(a, b):
    # Même géométrie exigée pour un essai à population et caméra fixes.
    if verifier_rapport(a) != verifier_rapport(b):
        raise ValueError("La scène, la caméra ou la population diffère entre A et B")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("a", type=Path)
    p.add_argument("b", type=Path)
    args = p.parse_args()
    verifier_paire(*(json.loads(x.read_text(encoding="utf-8")) for x in (args.a, args.b)))
    print("Preuves de soumission de forêt compatibles. Image et performances à vérifier séparément.")
