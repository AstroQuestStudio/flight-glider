#!/usr/bin/env python3
"""NG-02 : Audit reproductible de tous les fichiers sous assets/.

Génère et vérifie :
- `assets/manifest.json` (inventaire machine-readable avec SHA-256, commit amont, licence SPDX, source éditable, statut)
- `THIRD_PARTY_NOTICES.md` (notices d'attribution et licences tierces pour distribution)

Usage :
  python tools/audit_assets.py --write   # Met à jour manifest.json et THIRD_PARTY_NOTICES.md
  python tools/audit_assets.py --check   # Vérifie la cohérence exacte (SHA-256 et couverture 100 % des fichiers)
"""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from functools import cache
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS_DIR = ROOT / "assets"
MANIFEST_PATH = ASSETS_DIR / "manifest.json"
NOTICES_PATH = ROOT / "THIRD_PARTY_NOTICES.md"
PBR_DIR = "assets/textures/pbr-fr"
PBR_INDEX = f"{PBR_DIR}/index.json"

ASK21_REPO = "https://github.com/viktorradnai/flightgear-ask21"
ASK21_COMMIT = "fa350ab56f3eb1ae8427b4b6f00c4f97edc174f6"
ASK21_DATE = "2020-07-19"
ASK21_AUTH = "Heiko Schulz, Detlef Faber, Thomas Polzer, Viktor Radnai, Benedikt Wolf, Gilberto Agostinho & FlightGear ASK21 contributors"

ASK21_MRCHILL_REPO = "https://github.com/MrChillStorm/ask21"
ASK21_MRCHILL_COMMIT = "875ee91491b99e4b4ed5a814199a67c99d1f52fb"
ASK21_MRCHILL_AUTH = "Heiko Schulz, Detlef Faber, Thomas Polzer, Viktor Radnai, Bea & Benedikt Wolf, Gilberto Agostinho, Patrice Poly, Herbert Wagner, Anders Gidenstam, MrChillStorm"

DG101G_REPO = "https://github.com/FGMEMBERS/DG-101G"
DG101G_COMMIT = "aa99167f4386e23edceadcae85a055c3cf31181b"

ASW20_REPO = "https://github.com/FGMEMBERS/asw20"
ASW20_COMMIT = "185cdd249507e5b8d0c7a6c57249cca9124f1dcf"

FRANCE_GEOJSON_REPO = "https://github.com/gregoiredavid/france-geojson"
FRANCE_GEOJSON_COMMIT = "5d34ee6d0140c29f785fdb047d9329f1aab58833"


TEXT_EXTENSIONS = {".ac", ".csv", ".txt", ".toml", ".json", ".md"}


def canonical_bytes(path: Path) -> bytes:
    """Octets tels que Git les stocke : `* text=auto` convertit CRLF en LF à
    l'archivage, donc une copie Windows (autocrlf) et une copie Linux (CI)
    doivent donner la même empreinte. Les binaires restent intacts."""
    data = path.read_bytes()
    if path.suffix.lower() in TEXT_EXTENSIONS:
        data = data.replace(b"\r\n", b"\n")
    return data


def sha256_file(path: Path) -> str:
    return hashlib.sha256(canonical_bytes(path)).hexdigest()


def git_tracked_assets() -> list[str]:
    out = subprocess.check_output(
        ["git", "ls-files", "assets/"], cwd=ROOT, text=True
    ).splitlines()
    return sorted(p.replace("\\", "/") for p in out if p.strip())


@cache
def pbr_provenance() -> tuple[dict, dict]:
    index = json.loads((ROOT / PBR_INDEX).read_text(encoding="utf-8"))
    maps = {
        f"{PBR_DIR}/{card['fichier']}": (material["materiau"], card["sha256"])
        for material in index["materiaux"]
        for card in material["cartes"].values()
    }
    return index, maps


def classify_asset(rel: str) -> dict:
    # Base metadata record
    rec = {
        "path": rel,
        "upstream_url": "",
        "upstream_commit": "",
        "author": "",
        "date": "",
        "spdx": "NONE",
        "editable_source": "",
        "modifications": "aucune",
        "attribution": "",
        "fidelity": "N/A",
        "status": "quarantine",
        "notes": "",
    }

    if rel == "assets/REGISTRE.md" or rel == "assets/manifest.json":
        rec.update(
            upstream_url="local:AstroQuestStudio/flight-glider",
            author="AstroQuestStudio",
            date="2026-12-07",
            spdx="LicenseRef-FlightGlider-ProjectDoc",
            editable_source=rel,
            status="approved",
            notes="Registre et manifeste du projet",
        )
    elif rel.startswith("assets/aircraft/") and rel.endswith("aircraft.toml"):
        rec.update(
            upstream_url="local:Aircraft-SDK",
            author="AstroQuestStudio",
            date="2026-12-07",
            spdx="LicenseRef-FlightGlider-Code",
            editable_source=rel,
            status="approved",
            notes="Manifeste Aircraft SDK (NG-04/NG-05)",
        )
    elif rel == "assets/fonts/OFL-Barlow.txt":
        rec.update(
            upstream_url="https://github.com/google/fonts/tree/main/ofl/barlow",
            author="The Barlow Project Authors (Jeremy Tribby)",
            date="2026-12-06",
            spdx="OFL-1.1",
            editable_source=rel,
            attribution="Barlow Font Family — Copyright 2017 The Barlow Project Authors (SIL OFL 1.1)",
            status="approved",
        )
    elif rel.startswith("assets/fonts/Barlow"):
        rec.update(
            upstream_url="https://github.com/google/fonts/tree/main/ofl/barlow",
            author="The Barlow Project Authors (Jeremy Tribby)",
            date="2026-12-06",
            spdx="OFL-1.1",
            editable_source=rel,
            attribution="Barlow Font Family — Copyright 2017 The Barlow Project Authors (SIL OFL 1.1)",
            status="approved",
        )
    elif rel == "assets/carte/aerodromes.csv":
        rec.update(
            upstream_url="https://davidmegginson.github.io/ourairports-data/airports.csv",
            author="OurAirports contributors",
            date="2026-12-06",
            spdx="CC0-1.0",
            editable_source=rel,
            modifications="57 aérodromes français sélectionnés pour le vol à voile",
            attribution="Data derived from OurAirports (Public Domain)",
            fidelity="Estime (liste non validée FFVP)",
            status="approved",
        )
    elif rel == "assets/carte/pistes_fr.csv":
        rec.update(
            upstream_url="https://davidmegginson.github.io/ourairports-data/runways.csv",
            author="OurAirports contributors",
            date="2026-12-06",
            spdx="CC0-1.0",
            editable_source=rel,
            modifications="47 pistes françaises extraites pour l'affichage aérodrome",
            attribution="Data derived from OurAirports (Public Domain)",
            fidelity="Estime (données OurAirports non recoupées SIA)",
            status="approved",
        )
    elif rel == "assets/carte/pistes_monde.csv":
        rec.update(
            upstream_url="https://davidmegginson.github.io/ourairports-data/runways.csv",
            author="OurAirports contributors",
            date="2026-12-28",
            spdx="CC0-1.0",
            editable_source=rel,
            modifications="34 848 pistes ouvertes d'au moins 150 m, hors France, réduites à onze colonnes ; seuils sans coordonnées estimés d'après le cap et la longueur",
            attribution="Data derived from OurAirports (Public Domain)",
            fidelity="Estime (OurAirports non recoupé)",
            status="approved",
        )
    elif rel == "assets/carte/aerodromes_monde.csv":
        rec.update(
            upstream_url="https://davidmegginson.github.io/ourairports-data/airports.csv",
            author="OurAirports contributors",
            date="2026-12-08",
            spdx="CC0-1.0",
            editable_source=rel,
            modifications="48 091 aérodromes du monde réduits à neuf colonnes pour le globe terrestre",
            attribution="Data derived from OurAirports (Public Domain)",
            fidelity="Estime (OurAirports non recoupé)",
            status="approved",
        )
    elif rel == "assets/carte/terre_4096.jpg":
        rec.update(
            upstream_url="https://www.naturalearthdata.com/downloads/10m-natural-earth-1/10m-natural-earth-1-with-shaded-relief-and-water/",
            author="Natural Earth (Tom Patterson, NACIS)",
            date="2026-12-08",
            spdx="CC0-1.0",
            editable_source=rel,
            modifications="Natural Earth I, réduit à 4096 x 2048 pour le globe terrestre",
            attribution="Made with Natural Earth (domaine public)",
            fidelity="Estime (illustration cartographique, pas une mesure)",
            status="approved",
            notes="Natural Earth est placé dans le domaine public ; page de licence non rouverte pour cette PR",
        )
    elif rel in ("assets/carte/terrains_fr.csv", "assets/carte/pistes_sia_fr.csv"):
        rec.update(
            upstream_url="https://www.sia.aviation-civile.gouv.fr/media/dvd/eAIP_26_NOV_2026/FRANCE/AIRAC-2026-11-26/html/eAIP/FR-AD-1.3-fr-FR.html",
            author="DGAC / Service de l'Information Aéronautique (SIA)",
            date="2026-12-08",
            spdx="LicenseRef-Licence-Ouverte-SIA",
            editable_source=rel,
            modifications="Relevé manuel AD 1.3 et Atlas VAC, AIRAC 12/26, pour la simulation",
            attribution="Contient des données du SIA (DGAC), Licence Ouverte du SIA ; données de simulation, ne pas utiliser pour la navigation réelle",
            fidelity="Constructeur (publication officielle SIA, relevé du 08/12/2026)",
            status="approved",
            notes="Licence citée par les en-têtes du CSV ; texte de la licence non relu par l'équipe (à vérifier avant distribution NG-38)",
        )
    elif rel == "assets/carte/france_contour.txt":
        rec.update(
            upstream_url=f"{FRANCE_GEOJSON_REPO}/blob/{FRANCE_GEOJSON_COMMIT}/metropole.geojson",
            upstream_commit=FRANCE_GEOJSON_COMMIT,
            author="IGN (Admin Express COG 2018) / Grégoire David",
            date="2018-10-16",
            spdx="Etalab-2.0",
            editable_source=rel,
            modifications="Simplification Douglas-Peucker 0.03 deg (métropole) / 0.005 deg (Corse)",
            attribution="Contient des informations publiques IGN Admin Express 2018 via gregoiredavid/france-geojson (Licence Ouverte Etalab, README/composer.json vérifiés)",
            fidelity="Mesure simplifiée carte menu",
            status="approved",
            notes="Licence Ouverte vérifiée dans README.md et composer.json du dépôt amont",
        )
    elif rel in ("assets/models/cockpit.glb", "assets/models/pilote.glb"):
        script = "tools/blender/cockpit.py" if "cockpit.glb" in rel else "tools/blender/pilote.py"
        rec.update(
            upstream_url=f"local:{script}",
            author="AstroQuestStudio / scripts Blender",
            date="2026-12-06",
            spdx="LicenseRef-FlightGlider-Code",
            editable_source=script,
            modifications="Généré de façon reproductible sous Blender 5.3",
            fidelity="Prototype générique (à ne pas confondre avec un appareil réel)",
            status="approved",
        )
    elif rel.startswith(("assets/models/foret/", "assets/textures/foret/", "assets/textures/nuages/")):
        script = (
            "tools/nuages.py"
            if "/nuages/" in rel
            else "tools/blender/foret_textures.py"
            if rel.endswith("feuillage.png")
            else "tools/blender/foret.py"
        )
        rec.update(
            upstream_url=f"local:{script}",
            author="AstroQuestStudio / scripts Python et Blender",
            date="2026-12-28",
            spdx="LicenseRef-FlightGlider-Code",
            editable_source=script,
            modifications="Généré de façon reproductible par code (aucune photo ni texture tierce)",
            fidelity="Formes inventées d'après les silhouettes courantes",
            status="approved",
        )
    elif rel.startswith("assets/models/planeurs/") and rel.endswith(".glb"):
        rec.update(
            upstream_url="local:tools/blender/aeronefs/construire.py",
            upstream_commit=ASK21_MRCHILL_COMMIT,
            author=f"AstroQuestStudio ; pilote, instruments et habillage de référence : {ASK21_MRCHILL_AUTH}",
            date="2026-12-28",
            spdx="GPL-2.0-or-later",
            editable_source="tools/blender/aeronefs/construire.py",
            modifications="Construit sous Blender 4.0 à partir de tools/blender/aeronefs et tools/blender/pieces ; éléments FlightGear ASK 21 retouchés (maillage, matériaux, textures)",
            attribution=f"Flight Glider, avec des éléments des modèles ASK 21 de FlightGear ({ASK21_MRCHILL_REPO}, {ASK21_REPO}) — GPL-2.0-or-later",
            fidelity="Cotes publiées ; postes des monoplaces à disposition supposée, non comparés à des photos",
            status="approved",
            notes="Profils d'aile : base UIUC (M. Selig) via aerosandbox (MIT). Marquages : police Barlow (OFL-1.1).",
        )
    elif rel == "assets/models/remorqueur/dr400_180r.glb":
        rec.update(
            upstream_url="local:tools/blender/build_fleet_glb.py",
            author="AstroQuestStudio",
            date="2026-12-08",
            spdx="CC0-1.0",
            editable_source="tools/blender/build_fleet_glb.py",
            modifications="Géométrie paramétrique (profils, ailes lofées, fuselage spline, verrière, gouvernes) générée sous Blender 4.0",
            attribution="Remorqueur paramétrique Flight Glider (CC0 1.0 Universal · AstroQuestStudio)",
            fidelity="Prototype géométrique CC0 généré par code",
            status="approved",
        )
    elif rel == "assets/models/planeurs/ask21.ac" or rel.startswith("assets/models/cockpit/"):
        sub = (
            "Models/ask21.ac"
            if rel.endswith("ask21.ac")
            else f"Models/Interior/{Path(rel).name}"
            if Path(rel).name in ("interior.ac",)
            else f"Models/Interior/Pilots/{Path(rel).name}"
            if Path(rel).name in ("pilots.ac",)
            else f"Models/Interior/Panel/{Path(rel).name}"
            if Path(rel).name in ("panelF.ac",)
            else "Models/Interior/Panel/Instruments/"
        )
        rec.update(
            upstream_url=f"{ASK21_REPO}/tree/{ASK21_COMMIT}/{sub}",
            upstream_commit=ASK21_COMMIT,
            author=ASK21_AUTH,
            date=ASK21_DATE,
            spdx="GPL-2.0-or-later",
            editable_source=rel,
            modifications="Copié tel quel ; compatible GPL-3.0-or-later (vérifié dans AUTHORS.md amont : GPL v2 or any later)",
            attribution="Schleicher ASK 21 (FlightGear) — Viktor Radnai, Heiko Schulz, Detlef Faber, Thomas Polzer, Benedikt Wolf, Gilberto Agostinho & contributors (GPL-2.0-or-later)",
            fidelity="Maillage réel FlightGear ASK21 (textures PNG amont absentes du dépôt)",
            status="approved",
            notes="En-tête AUTHORS.md amont confirme explicitement GPL-2.0-or-later. Attention : les textures référencées (blank.png, etc.) ne sont pas encore importées.",
        )
    elif rel in ("assets/models/planeurs/dg101g.ac", "assets/models/remorqueur/wt9_dynamic.ac"):
        sub = (
            "Models/dg101g.ac"
            if "dg101g" in rel
            else "Models/Dragger/wt9_dynamic.ac"
        )
        rec.update(
            upstream_url=f"{DG101G_REPO}/blob/{DG101G_COMMIT}/{sub}",
            upstream_commit=DG101G_COMMIT,
            author="Nikolaus Kerner / Klaus Kerner / FGMEMBERS",
            date="2019-09-23",
            spdx="LicenseRef-FlightGear-Unverified-NoCOPYING",
            editable_source=rel,
            modifications="Copié tel quel",
            attribution="DG-101G / WT9 Dynamic (FGMEMBERS/DG-101G) — Nikolaus & Klaus Kerner",
            fidelity="Maillage réel DG-101G / WT9 (pas de fichier COPYING dans le dépôt amont)",
            status="quarantine",
            notes="QUARANTAINE NG-02 : aucun fichier COPYING/LICENSE ni en-tête de licence explicite dans FGMEMBERS/DG-101G ou FGAddon/DG-101G. À confirmer ou remplacer avant distribution publique.",
        )
    elif rel == "assets/models/planeurs/asw20.ac":
        rec.update(
            upstream_url=f"{ASW20_REPO}/blob/{ASW20_COMMIT}/Models/JSBSim/asw20.ac",
            upstream_commit=ASW20_COMMIT,
            author="Roland Struck, Michael Selig, D-NXKT / FGMEMBERS",
            date="2017-05-27",
            spdx="LicenseRef-GNU-GPL-Version-Unspecified",
            editable_source=rel,
            modifications="Copié tel quel",
            attribution="ASW 20 (FGMEMBERS/asw20) — Roland Struck & FlightGear contributors",
            fidelity="Maillage ASW 20 (version GPL non précisée dans README.asw20.html)",
            status="quarantine",
            notes="QUARANTAINE NG-02 : README.asw20.html cite GNU GPL sans préciser v2-only vs v2-or-later, pas de COPYING racine. À confirmer ou remplacer avant distribution publique.",
        )
    elif rel.startswith("assets/textures/facades/"):
        pack = "PaintedPlaster017" if "enduit" in rel else "RoofingTiles013A"
        rec.update(
            upstream_url=f"https://ambientcg.com/view?id={pack}",
            author="ambientCG",
            date="2026-12-01",
            spdx="CC0-1.0",
            editable_source=rel,
            attribution=f"Texture {pack} by ambientCG (CC0 1.0 Universal)",
            status="approved",
        )
    elif rel.startswith("assets/textures/sol/"):
        pack = (
            "Grass004"
            if "herbe" in rel
            else "Ground037"
            if "terre" in rel
            else "Asphalt031"
        )
        rec.update(
            upstream_url=f"https://ambientCG.com/view?id={pack}".replace("CG", "cg"),
            author="ambientCG",
            date="2026-12-01",
            spdx="CC0-1.0",
            editable_source=rel,
            attribution=f"Texture {pack} by ambientCG (CC0 1.0 Universal)",
            status="approved",
        )
    elif rel in (
        "assets/textures/manifeste-ambientcg.json",
        "assets/textures/stats-textures.json",
    ):
        rec.update(
            upstream_url=f"local:{rel}",
            author="AstroQuestStudio",
            date="2026-12-01",
            spdx="LicenseRef-FlightGlider-ProjectDoc",
            editable_source=rel,
            status="approved",
        )
    elif rel == PBR_INDEX:
        rec.update(
            author="AstroQuestStudio",
            spdx="LicenseRef-FlightGlider-ProjectDoc",
            editable_source=PBR_INDEX,
            status="approved",
            notes="Provenance du pack PBR France",
        )
    elif rel.startswith(f"{PBR_DIR}/"):
        index, maps = pbr_provenance()
        material, expected_hash = maps[rel]
        if sha256_file(ROOT / rel) != expected_hash:
            raise ValueError(f"{rel} : empreinte différente de {PBR_INDEX}")
        rec.update(
            upstream_url=f"local:{PBR_INDEX}",
            author=index["auteur"],
            date=index["date"],
            spdx=index["licence"],
            editable_source="tools/gen_pbr_textures.py",
            modifications="Raccord et cartes dérivées avec NumPy et Pillow",
            attribution=f"Flight Glider, {material} · {index['auteur']} · {index['licence']} · {index['licence_url']}",
            status="approved",
            notes=f"Prompt et SHA-256 de la source dans {PBR_INDEX}. Outil : {index['outil']}.",
        )
    elif rel.startswith("assets/textures/") and "/gen/" not in rel:
        rec.update(
            upstream_url="local:tools/blender/textures.py",
            author="AstroQuestStudio / script Python",
            date="2026-11-30",
            spdx="LicenseRef-FlightGlider-Code",
            editable_source="tools/blender/textures.py",
            modifications="Généré de façon reproductible (NumPy/Pillow)",
            status="approved",
        )
    elif rel.startswith("assets/textures/gen/"):
        rec.update(
            upstream_url="local:tools/gen_cc0_textures.py",
            author="AstroQuestStudio",
            date="2026-12-08",
            spdx="CC0-1.0",
            editable_source="tools/gen_cc0_textures.py",
            modifications="Synthèse procédurale mathématique périodique sans couture (NG-38)",
            attribution="Textures procédurales Flight Glider (CC0 1.0 Universal · AstroQuestStudio)",
            fidelity="Texture procédurale sans couture CC0",
            status="approved",
            notes="Texture procédurale mathématique générée hors-ligne sous CC0-1.0.",
        )
    elif rel == "assets/menu/logo.png":
        rec.update(
            upstream_url="local:tools/gen_cc0_textures.py",
            author="AstroQuestStudio",
            date="2026-12-08",
            spdx="CC0-1.0",
            editable_source="tools/gen_cc0_textures.py",
            modifications="Emblème vectoriel géométrique généré par Pillow",
            attribution="Logo Flight Glider (CC0 1.0 Universal · AstroQuestStudio)",
            status="approved",
            notes="Logo généré hors-ligne sous CC0-1.0.",
        )
    elif rel in ("assets/menu/scene_alpes.jpg", "assets/menu/scene_corbas_pro.jpg") or rel.startswith("assets/menu/scene"):
        rec.update(
            upstream_url="local:fg-rendu --capture",
            author="AstroQuestStudio (capture du simulateur)",
            date="2026-12-08",
            spdx="LicenseRef-Capture-IGN-Mixed",
            editable_source="fg-rendu --capture",
            attribution="Capture in-engine (IGN Licence Ouverte Etalab 2.0 + ambientCG CC0 + ASK21 GPL-2.0-or-later + CC0)",
            status="approved",
            notes="Capture in-engine propre sans aucun asset en quarantaine.",
        )
    elif rel.startswith("assets/aerodromes/"):
        rec.update(
            upstream_url="https://www.openstreetmap.org/copyright",
            author="Les contributeurs d'OpenStreetMap ; relevé AstroQuestStudio sur IGN BD ORTHO et BD TOPO",
            date="2026-12-28",
            spdx="ODbL-1.0",
            editable_source=rel,
            modifications="Extraits d'OpenStreetMap complétés par un relevé des vues et bâtiments de l'IGN",
            attribution="© les contributeurs d'OpenStreetMap (ODbL 1.0) ; IGN BD ORTHO et BD TOPO (Licence Ouverte Etalab 2.0)",
            fidelity="Positions relevées ; hauteur du radôme et habillage des hangars estimés",
            status="approved",
        )
    elif rel.startswith(("assets/menu/affiches/", "assets/menu/vignettes/", "assets/menu/hangar/")):
        script = (
            "tools/blender/affiches/vignettes.py" if "/vignettes/" in rel else "tools/blender/affiches/monter.py"
        )
        rec.update(
            upstream_url=f"local:{script}",
            author=f"AstroQuestStudio (rendus) ; planeurs avec des éléments de {ASK21_MRCHILL_AUTH}",
            date="2026-12-28",
            spdx="GPL-2.0-or-later",
            editable_source=script,
            modifications="Rendus de nos modèles sous Blender 4.0 ; ciels, nuages et paysages calculés par code (aucune photo)",
            attribution=f"Images Flight Glider, planeurs avec des éléments des modèles ASK 21 de FlightGear ({ASK21_MRCHILL_REPO}, {ASK21_REPO}) — GPL-2.0-or-later",
            status="approved",
            notes="Licence des modèles rendus reprise par prudence.",
        )
    elif rel == "assets/models/hangar/hangar.glb":
        rec.update(
            upstream_url="local:tools/blender/hangar/construire.py",
            author="AstroQuestStudio / script Blender",
            date="2026-12-28",
            spdx="LicenseRef-FlightGlider-Code",
            editable_source="tools/blender/hangar/construire.py",
            modifications="Généré de façon reproductible sous Blender 4.0 (béton calculé par code, lettrage police Barlow OFL-1.1)",
            fidelity="Hangar de club générique, pas un relevé d'un bâtiment réel",
            status="approved",
        )
    return rec


def build_manifest() -> dict:
    entries = []
    for i, rel in enumerate(git_tracked_assets(), start=1):
        rec = classify_asset(rel)
        p = ROOT / rel
        rec["asset_id"] = f"AST-{i:03d}"
        rec["size_bytes"] = len(canonical_bytes(p))
        rec["sha256"] = sha256_file(p)
        entries.append(rec)

    counts = {"approved": 0, "quarantine": 0, "rejected": 0}
    for e in entries:
        counts[e["status"]] = counts.get(e["status"], 0) + 1

    return {
        "schema_version": 1,
        "generated_by": "tools/audit_assets.py",
        "counts": counts,
        "total_tracked_assets": len(entries),
        "optional_catalog": "assets/textures/manifeste-ambientcg.json",
        "entries": entries,
    }


def render_notices(manifest: dict) -> str:
    lines = [
        "# THIRD-PARTY NOTICES — Flight Glider",
        "",
        "Ce fichier rassemble automatiquement les attributions et licences des ressources tierces intégrées dans `assets/` (généré par `tools/audit_assets.py` depuis `assets/manifest.json`).",
        "",
        "## Résumé des statuts (NG-02)",
        f"- Total des assets suivis dans Git : **{manifest['total_tracked_assets']}**",
        f"- Approuvés : **{manifest['counts'].get('approved', 0)}**",
        f"- En quarantaine (à clarifier ou remplacer avant distribution publique `NG-38`) : **{manifest['counts'].get('quarantine', 0)}**",
        "",
        "---",
        "",
        "## Licences tierces approuvées",
        "",
        "### 1. Schleicher ASK 21 (modèles `.ac` extérieur, cockpit et instruments Winter) — GNU GPL v2 ou ultérieure (`GPL-2.0-or-later`)",
        f"- Source : {ASK21_REPO} (commit `{ASK21_COMMIT}`)",
        f"- Auteurs : {ASK21_AUTH}",
        "- Licence : `GPL-2.0-or-later` (confirmée dans `AUTHORS.md` et en-têtes Nasal amont ; compatible `GPL-3.0-or-later`).",
        "",
        "#### Planeurs et cockpits `.glb` (`assets/models/planeurs/`) — GNU GPL v2 ou ultérieure",
        f"- Sources : {ASK21_MRCHILL_REPO} (commit `{ASK21_MRCHILL_COMMIT}`) et {ASK21_REPO}.",
        f"- Auteurs : {ASK21_MRCHILL_AUTH}.",
        "- Repris et modifiés : pilote assis (les cinq planeurs), intérieur, planches et textures du poste de l'ASK 21.",
        "- Source préférée pour modification : `tools/blender/aeronefs/` (fichiers amont dans `sources_gpl/`, texte de la licence dans `sources_gpl/COPYING`) et `tools/blender/pieces/`.",
        "- Profils d'aile : base UIUC (Michael Selig) via le paquet `aerosandbox` (MIT).",
        "",
        "### 2. Textures PBR `ambientCG` — Creative Commons CC0 1.0 Universal (`CC0-1.0`)",
        "- Source : https://ambientcg.com (`PaintedPlaster017`, `RoofingTiles013A`, `Grass004`, `Ground037`, `Asphalt031` + catalogue optionnel `manifeste-ambientcg.json`).",
        "",
        "### 3. Polices `Barlow` — SIL Open Font License 1.1 (`OFL-1.1`)",
        "- Source : https://github.com/google/fonts/tree/main/ofl/barlow",
        "- Copyright 2017 The Barlow Project Authors (`assets/fonts/OFL-Barlow.txt`).",
        "",
        "### 4. Données géographiques et aéronautiques",
        "- **IGN (Géoplateforme / Admin Express 2018)** : Licence Ouverte Etalab 2.0 (`Etalab-2.0`), incluant `gregoiredavid/france-geojson` (`5d34ee6d`).",
        "- **OurAirports** (`aerodromes.csv`, `aerodromes_monde.csv`, `pistes_fr.csv`, `pistes_monde.csv`) : Domaine public (`CC0-1.0` / PD).",
        "- **OpenStreetMap** (`assets/aerodromes/`) : © les contributeurs d'OpenStreetMap, Open Database License (`ODbL-1.0`), https://www.openstreetmap.org/copyright. Les fiches d'aérodrome sont elles-mêmes publiées sous ODbL.",
        "",
        "Données téléchargées pendant le jeu, hors de France (non redistribuées avec lui, gardées en cache local) :",
        "",
        "- **Terrain Tiles** (AWS Open Data) : relief. Attributions : https://github.com/tilezen/joerd/blob/master/docs/attribution.md",
        "- **Sentinel-2 cloudless 2016** : « Sentinel-2 cloudless - https://s2maps.eu by EOX IT Services GmbH (Contains modified Copernicus Sentinel data 2016) », `CC-BY-4.0`. Les millésimes suivants sont sous licence non commerciale : ne pas les substituer.",
        "",
        "### 5. Textures PBR France — Creative Commons Attribution 4.0 (`CC-BY-4.0`)",
        f"- Attribution : AstroQuestStudio. Sources et modifications : [{PBR_INDEX}]({PBR_INDEX}).",
        "- Licence : https://creativecommons.org/licenses/by/4.0/.",
        "",
        "---",
        "",
        "## Ressources en quarantaine (bloquantes avant publication `NG-38`)",
        "",
        "| Fichier | Raison / SPDX actuel | Note |",
        "|---|---|---|",
    ]
    for e in manifest["entries"]:
        if e["status"] != "approved":
            lines.append(f"| `{e['path']}` | `{e['spdx']}` | {e['notes']} |")
    lines.append("")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()

    manifest = build_manifest()
    notices = render_notices(manifest)

    if args.write:
        MANIFEST_PATH.write_text(
            json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )
        NOTICES_PATH.write_text(notices, encoding="utf-8")
        print(
            f"Écrit {MANIFEST_PATH.relative_to(ROOT)} ({manifest['total_tracked_assets']} assets) et {NOTICES_PATH.relative_to(ROOT)}"
        )
        return 0

    if not MANIFEST_PATH.exists():
        print("ERREUR: assets/manifest.json manquant", file=sys.stderr)
        return 1
    existing = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    by_path = {e["path"]: e for e in existing.get("entries", [])}
    tracked = git_tracked_assets()
    missing = [p for p in tracked if p not in by_path]
    if missing:
        print(f"ERREUR: assets absents du manifeste : {missing}", file=sys.stderr)
        return 1
    bad_hash = [
        p
        for p in tracked
        if p != "assets/manifest.json"
        and sha256_file(ROOT / p) != by_path[p].get("sha256")
    ]
    if bad_hash:
        print(f"ERREUR: SHA-256 modifiés sans mise à jour : {bad_hash}", file=sys.stderr)
        return 1
    if not NOTICES_PATH.exists():
        print("ERREUR: THIRD_PARTY_NOTICES.md manquant", file=sys.stderr)
        return 1
    print(f"OK: {len(tracked)} assets vérifiés (SHA-256 + notices)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
