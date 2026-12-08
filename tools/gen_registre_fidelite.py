#!/usr/bin/env python3
"""Génère `docs/REGISTRE-FIDELITE.md` depuis les manifestes `assets/aircraft/*/aircraft.toml` (CA-04, CA-05, CA-38).

Le registre n'est plus rédigé à la main : les capacités, les configurations (envergures, masses, centrage, vitesses,
polaire) et leur statut (source / estimé / inconnu) viennent des manifestes. Les sections sans manifeste
(remorqueurs, câble, atmosphère, formation) sont dans `tools/registre_fidelite_statique.md`, autour du marqueur
`<!--APPAREILS-->`.

Une donnée du manifeste s'écrit `"valeur unité | statut | source"` (voir `crates/fg-vol/src/sdk.rs`).

Usage :
  python tools/gen_registre_fidelite.py            # réécrit docs/REGISTRE-FIDELITE.md
  python tools/gen_registre_fidelite.py --check    # échoue si le registre n'est pas à jour (CI)
"""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AIRCRAFT_DIR = ROOT / "assets" / "aircraft"
STATIQUE = ROOT / "tools" / "registre_fidelite_statique.md"
SORTIE = ROOT / "docs" / "REGISTRE-FIDELITE.md"

MARQUE = {"source": "S", "estime": "E", "inconnu": "?"}

# Unités → SI, identiques à celles du lecteur Rust.
SI = {
    "m": 1.0, "cm": 0.01, "mm": 0.001,
    "kg": 1.0, "L": 1.0,
    "m/s": 1.0, "km/h": 1 / 3.6, "kt": 1852 / 3600,
    "m2": 1.0, "m²": 1.0, "": 1.0,
}


def lire(brut: str | None):
    """`"valeur | statut | source"` -> (texte de valeur, statut, source). Absent = inconnu."""
    if brut is None:
        return None, "inconnu", "absent du manifeste"
    morceaux = [m.strip() for m in brut.split("|", 2)]
    morceaux += [""] * (3 - len(morceaux))
    valeur, statut, source = morceaux
    statut = {"estimé": "estime"}.get(statut, statut)
    if statut not in MARQUE:
        raise ValueError(f"statut invalide « {statut} » dans « {brut} »")
    return (None if statut == "inconnu" else valeur), statut, source


def nombre_si(texte: str) -> float:
    n, _, u = texte.partition(" ")
    return float(n) * SI[u.strip()]


def fmt(brut, unite: str = "", ndec: int = 1) -> str:
    """Valeur affichée dans l'unité `unite` (SI converti), suivie de la marque de statut."""
    valeur, statut, _ = lire(brut)
    if valeur is None:
        return "inconnu"
    if valeur in ("oui", "non", "fixe", "rentrant", "aucun", "fes", "turbo", "autonome", "piston"):
        return f"{valeur} ({MARQUE[statut]})"
    v = nombre_si(valeur) / SI[unite]
    txt = f"{v:.{ndec}f}".rstrip("0").rstrip(".") if ndec else f"{v:.0f}"
    return f"{txt} {unite} ({MARQUE[statut]})".replace(".", ",").replace(" ()", "")


def sources_de(d: dict) -> list[str]:
    """URL distinctes citées par un appareil (capacités + configurations)."""
    vus: list[str] = []
    lots = [d.get("capabilities", {})] + list(d.get("configurations", []))
    for lot in lots:
        for cle, brut in lot.items():
            if not isinstance(brut, str) or "|" not in brut:
                continue
            _, statut, source = lire(brut)
            if statut != "inconnu" and source and source not in vus:
                vus.append(source)
    return vus


def section_appareils() -> str:
    fichiers = sorted(AIRCRAFT_DIR.glob("*/aircraft.toml"))
    appareils = [(f.parent.name, tomllib.loads(f.read_text(encoding="utf-8"))) for f in fichiers]
    out: list[str] = []
    out.append("## 1. Planeurs et avions : identité, capacités et configurations\n")
    out.append(
        "> Généré par `tools/gen_registre_fidelite.py` depuis `assets/aircraft/*/aircraft.toml` : ne pas modifier à la main.\n"
        ">\n"
        "> Statut de chaque donnée : **S** = source (publiée, URL citée), **E** = estimé (calcul ou source secondaire), "
        "**inconnu** = introuvable (aucun chiffre inventé). Le cœur de simulation lit les mêmes manifestes "
        "(`fg_vol::sdk::capacites`) et refuse les commandes que l'appareil n'a pas.\n"
    )
    out.append("### 1.1 Identité par couche (géométrie, physique, cockpit, validation)\n")
    out.append(
        "| Appareil | Géométrie (modèle 3D, provenance) | Physique (cellule réellement simulée) | Cockpit | "
        "Validation par source ou instructeur |"
    )
    out.append("|---|---|---|---|---|")
    noms = {i: d["name"] for i, d in appareils}
    for ident, d in appareils:
        m = d.get("meshes", {})
        prov = d.get("provenance", {})
        geo = f"`{m.get('exterior', 'inconnu')}` ({prov.get('license_spdx', 'licence inconnue')}, {prov.get('status', 'statut inconnu')})"
        cellule = d.get("simulated_airframe", "inconnue")
        if cellule == ident:
            physique = f"cellule propre (`{d.get('fidelity', 'Inconnu')}`, calage provisoire)"
        elif cellule == "remorqueur":
            physique = "modèle de remorqueur IA (pas de corps rigide)"
        else:
            physique = f"**PROTOTYPE** : vole avec la cellule {noms.get(cellule, cellule)} (`{cellule}`) ; seul le modèle 3D diffère"
        cockpit = f"`{m['cockpit']}`" if m.get("cockpit") else "aucun cockpit propre (cockpit générique)"
        valide = (
            "données publiées citées plus bas ; aucune validation par un instructeur ni par un vol réel ; non homologué"
            + ("" if d.get("allow_validated_training") else " ; interdit en formation validée")
        )
        out.append(f"| **{d['name']}** (`{ident}`) | {geo} | {physique} | {cockpit} | {valide} |")
    out.append("")
    out.append("### 1.2 Capacités\n")
    out.append("| Appareil | Train | Volets | Ballast eau | Ballast queue | Moteur | Formation validée | Fidélité du modèle de vol |")
    out.append("|---|---|---|---|---|---|---|---|")
    for ident, d in appareils:
        c = d.get("capabilities", {})
        formation = "autorisée" if d.get("allow_validated_training") else "interdite (`[PROTOTYPE]`)"
        out.append(
            f"| **{d['name']}** (`{ident}`) | {fmt(c.get('gear'))} | {fmt(c.get('flaps'))} | {fmt(c.get('water_ballast'))} "
            f"| {fmt(c.get('tail_ballast'))} | {fmt(c.get('engine'))} | {formation} | `{d.get('fidelity', 'Inconnu')}` |"
        )
    out.append("")
    out.append("### 1.3 Configurations\n")
    lignes = [
        ("Envergure", "wingspan", "m", 2),
        ("Surface alaire", "wing_area", "m²", 2),
        ("Winglets", "winglets", "", 0),
        ("Masse à vide", "empty_mass", "kg", 0),
        ("Masse maximale", "max_mass", "kg", 0),
        ("Pilote (min)", "pilot_min", "kg", 0),
        ("Pilote (max)", "pilot_max", "kg", 0),
        ("Ballast d'eau (max)", "water_ballast_max", "kg", 0),
        ("Ballast de queue (max)", "tail_ballast_max", "kg", 0),
        ("Centrage avant", "cg_front", "mm", 0),
        ("Centrage arrière", "cg_rear", "mm", 0),
        ("VNE", "v_ne", "km/h", 0),
        ("VA", "v_a", "km/h", 0),
        ("VT (remorquage avion)", "v_t", "km/h", 0),
        ("VW (treuil)", "v_w", "km/h", 0),
        ("Finesse maximale", "best_glide_ratio", "", 1),
        ("Vitesse de finesse max", "best_glide_speed", "km/h", 0),
        ("Chute minimale", "min_sink", "m/s", 2),
        ("Vitesse de chute mini", "min_sink_speed", "km/h", 0),
        ("Décrochage", "v_stall", "km/h", 0),
        ("Masse de la polaire", "polar_mass", "kg", 0),
    ]
    for ident, d in appareils:
        confs = d.get("configurations", [])
        out.append(f"#### {d['name']} (`{ident}`)\n")
        if not confs:
            out.append("Aucune configuration renseignée.\n")
            continue
        en_tete = "| Paramètre | " + " | ".join(
            c.get("label", c["id"]) + (" (défaut)" if c.get("default") else "") for c in confs
        ) + " |"
        out.append(en_tete)
        out.append("|---|" + "---|" * len(confs))
        for nom, cle, unite, ndec in lignes:
            out.append(f"| {nom} | " + " | ".join(fmt(c.get(cle), unite, ndec) for c in confs) + " |")
        reperes = sorted({c.get("cg_datum", "inconnu") for c in confs})
        out.append(f"\nRepère de centrage : {' ; '.join(reperes)}.")
        inconnus = d.get("unknowns", [])
        if inconnus:
            out.append("\nRéserves : " + " ; ".join(inconnus) + ".")
        out.append(f"\nModèle 3D : `{d.get('meshes', {}).get('exterior', 'inconnu')}`. Sources citées :")
        for u in sources_de(d):
            out.append(f"- {u}")
        out.append("")
    return "\n".join(out)


def generer() -> str:
    statique = STATIQUE.read_text(encoding="utf-8")
    if "<!--APPAREILS-->" not in statique:
        raise SystemExit("marqueur <!--APPAREILS--> absent de tools/registre_fidelite_statique.md")
    return statique.replace("<!--APPAREILS-->", section_appareils().rstrip() + "\n")


def main() -> int:
    texte = generer()
    if "--check" in sys.argv:
        actuel = SORTIE.read_text(encoding="utf-8") if SORTIE.exists() else ""
        if actuel.replace("\r\n", "\n") != texte:
            print("ERREUR : docs/REGISTRE-FIDELITE.md n'est pas à jour ; lancer tools/gen_registre_fidelite.py", file=sys.stderr)
            return 1
        print("OK : registre de fidélité à jour.")
        return 0
    SORTIE.write_text(texte, encoding="utf-8", newline="\n")
    print(f"écrit : {SORTIE.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
