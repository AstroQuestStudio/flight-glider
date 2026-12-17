#!/usr/bin/env python3
"""Valide une livraison d'images 2D pour l'interface (brief `_agents/interface/BRIEF-GEMINI.md`).

Contrôles automatiques : nommage, format, dimensions, poids, transparence, contraste du tiers gauche des fonds,
continuité d'un grain tuilable, conformité des icônes SVG, présence et complétude de PROVENANCE.csv.
NON contrôlable automatiquement (relecture humaine obligatoire) : absence de texte, de marque, de visage ou de pastiche
d'une œuvre existante dans les images.

Usage :
    python tools/valider_livraison_ui.py [dossier]            # rapport, code de sortie 1 s'il y a une erreur
    python tools/valider_livraison_ui.py dossier --integrer --droits-confirmes
        copie les fichiers valides dans assets/ui/ (ui_*) ou assets/tex/ (tex_*) avec leur PROVENANCE.csv
        (refusé sans --droits-confirmes).
"""

from __future__ import annotations

import argparse
import csv
import re
import shutil
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field
from pathlib import Path

from PIL import Image

RACINE = Path(__file__).resolve().parent.parent
DOSSIER_DEFAUT = RACINE / "_agents" / "interface" / "livraison"
DESTINATIONS = {"ui_": RACINE / "assets" / "ui", "tex_": RACINE / "assets" / "tex"}
COLONNES_PROVENANCE = [
    "fichier",
    "outil_et_version",
    "date",
    "prompt_complet",
    "image_de_reference_utilisee",
    "post_traitement",
]
NOM_GENERAL = re.compile(r"^(?:ui|tex)_[a-z0-9]+(?:_[a-z0-9]+)+\.(jpg|png|svg)$")
POIDS_MAX_JPG = 700 * 1024
POIDS_MAX_PNG = 2500 * 1024
# Rapport de contraste minimal du blanc sur le tiers gauche des fonds (WCAG AA, texte normal).
CONTRASTE_MIN = 4.5


@dataclass
class Resultat:
    erreurs: list[str] = field(default_factory=list)
    avertissements: list[str] = field(default_factory=list)
    valides: list[Path] = field(default_factory=list)


def luminance_relative(r: float, g: float, b: float) -> float:
    """Luminance relative WCAG d'une couleur sRGB (composantes 0 à 255)."""

    def lin(c: float) -> float:
        c /= 255.0
        return c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4

    return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)


def contraste_blanc(lum: float) -> float:
    return 1.05 / (lum + 0.05)


def luminance_p95_tiers_gauche(im: Image.Image) -> float:
    """95e centile de la luminance relative des pixels du tiers gauche (le pire cas pour du texte blanc)."""
    rgb = im.convert("RGB")
    w, h = rgb.size
    # Sous-échantillonnage : le contrôle porte sur des grandes zones, pas sur le détail.
    tiers = rgb.crop((0, 0, w // 3, h)).resize((max(1, w // 24), max(1, h // 8)))
    brut = tiers.tobytes()
    lums = sorted(luminance_relative(brut[i], brut[i + 1], brut[i + 2]) for i in range(0, len(brut), 3))
    return lums[int(0.95 * (len(lums) - 1))]


def part_transparente(im: Image.Image) -> float:
    if im.mode != "RGBA":
        return 0.0
    alpha = im.getchannel("A").resize((max(1, im.width // 8), max(1, im.height // 8)))
    px = alpha.tobytes()
    return sum(1 for a in px if a < 250) / len(px)


def ecarts_bords(im: Image.Image, horizontal: bool = True, vertical: bool = True) -> tuple[float, float]:
    """(écart moyen entre bords opposés, écart moyen entre pixels voisins), sur 0 à 255, en niveaux de gris.

    Une texture sans couture a un écart de bords du même ordre que l'écart entre voisins."""
    g = im.convert("L")
    w, h = g.size
    px = g.load()
    bords: list[int] = []
    if horizontal:
        bords += [abs(px[0, y] - px[w - 1, y]) for y in range(h)]
    if vertical:
        bords += [abs(px[x, 0] - px[x, h - 1]) for x in range(w)]
    voisins = [abs(px[x, y] - px[x + 1, y]) for y in range(0, h, max(1, h // 64)) for x in range(w - 1)]
    voisins += [abs(px[x, y] - px[x, y + 1]) for x in range(0, w, max(1, w // 64)) for y in range(h - 1)]
    moy = lambda v: sum(v) / len(v) if v else 0.0  # noqa: E731
    return moy(bords), moy(voisins)


def couture_visible(im: Image.Image, horizontal: bool = True, vertical: bool = True) -> tuple[bool, float, float]:
    """(couture visible ?, écart de bords, écart de voisins). Seuil : 2 fois l'écart de voisins, plancher 6/255."""
    bords, voisins = ecarts_bords(im, horizontal, vertical)
    return bords > max(6.0, 2.0 * voisins), bords, voisins


# (motif de nom, type de contrôle, dimensions attendues)
REGLES: list[tuple[re.Pattern, str, tuple[int, int] | None]] = [
    (re.compile(r"^ui_accueil_[a-z0-9_]+_3840x2160(_sombre)?\.jpg$"), "fond", (3840, 2160)),
    (re.compile(r"^ui_accueil_[a-z0-9_]+_3440x1440(_sombre)?\.jpg$"), "fond", (3440, 1440)),
    (re.compile(r"^ui_hangar_[a-z0-9_]+_1600x900\.png$"), "detoure", (1600, 900)),
    (re.compile(r"^ui_briefing_meteo_[a-z0-9_]+_800x450\.jpg$"), "vignette", (800, 450)),
    (re.compile(r"^ui_fond_grain_512x512\.png$"), "grain", (512, 512)),
    (re.compile(r"^ui_fond_vignette_1920x1080\.png$"), "voile", (1920, 1080)),
    (re.compile(r"^ui_icone_[a-z0-9_]+\.svg$"), "icone", None),
    (re.compile(r"^ui_debrief_medaille_[a-z0-9_]+_256x256\.png$"), "medaille", (256, 256)),
    (re.compile(r"^ui_zone_[a-z0-9_]+_800x450\.jpg$"), "vignette", (800, 450)),
    (re.compile(r"^tex_sol_[a-z0-9_]+_1024x1024\.jpg$"), "sol", (1024, 1024)),
    (re.compile(r"^tex_ciel_[a-z0-9_]+_4096x2048\.jpg$"), "panorama", (4096, 2048)),
    (re.compile(r"^tex_nuage_[a-z0-9_]+_512x512\.png$"), "nuage", (512, 512)),
]


def verifier_svg(chemin: Path, r: Resultat) -> None:
    nom = chemin.name
    try:
        arbre = ET.parse(chemin)
    except ET.ParseError as e:
        r.erreurs.append(f"{nom} : SVG illisible ({e})")
        return
    racine = arbre.getroot()
    if racine.get("viewBox", "").split() != ["0", "0", "24", "24"]:
        r.erreurs.append(f"{nom} : viewBox attendu « 0 0 24 24 », trouvé « {racine.get('viewBox')} »")
    texte = chemin.read_text(encoding="utf-8")
    interdits = ["<image", "<script", "<text", "<foreignObject", "http://", "https://", "xlink:href", "javascript:"]
    # L'espace de noms SVG lui-même contient « http:// » : on le retire avant de chercher les liens externes.
    sans_ns = texte.replace('xmlns="http://www.w3.org/2000/svg"', "")
    for motif in interdits:
        if motif in sans_ns:
            r.erreurs.append(f"{nom} : élément ou lien interdit « {motif} »")
    if "currentColor" not in texte:
        r.erreurs.append(f"{nom} : doit utiliser currentColor (une seule couleur, teintée par le jeu)")
    couleurs = set(re.findall(r'(?:fill|stroke)="(#[0-9a-fA-F]{3,8})"', texte))
    if couleurs:
        r.erreurs.append(f"{nom} : couleurs codées en dur {sorted(couleurs)} (utiliser currentColor)")
    epaisseurs = set(re.findall(r'stroke-width="([0-9.]+)"', texte))
    if epaisseurs and epaisseurs != {"1.75"}:
        r.erreurs.append(f"{nom} : épaisseur de trait {sorted(epaisseurs)}, attendu 1.75")
    if not epaisseurs:
        r.avertissements.append(f"{nom} : aucune épaisseur de trait explicite (1.75 attendu)")
    if len(texte) > 8 * 1024:
        r.erreurs.append(f"{nom} : {len(texte)} octets, une icône ne devrait pas dépasser 8 Ko")


def verifier_image(chemin: Path, type_: str, dims: tuple[int, int], r: Resultat) -> None:
    nom = chemin.name
    taille = chemin.stat().st_size
    try:
        im = Image.open(chemin)
        im.load()
    except Exception as e:  # noqa: BLE001 - fichier arbitraire
        r.erreurs.append(f"{nom} : image illisible ({e})")
        return
    attendu_fmt = "JPEG" if nom.endswith(".jpg") else "PNG"
    if im.format != attendu_fmt:
        r.erreurs.append(f"{nom} : format {im.format}, attendu {attendu_fmt} (extension trompeuse)")
    if im.size != dims:
        r.erreurs.append(f"{nom} : dimensions {im.size[0]}x{im.size[1]}, attendu {dims[0]}x{dims[1]}")
    limite = POIDS_MAX_JPG if attendu_fmt == "JPEG" else POIDS_MAX_PNG
    if taille > limite:
        r.erreurs.append(f"{nom} : {taille // 1024} Ko, maximum {limite // 1024} Ko")
    if type_ in ("detoure", "voile", "medaille", "nuage") and im.mode != "RGBA":
        r.erreurs.append(f"{nom} : transparence (RGBA) requise, mode {im.mode}")
    if type_ == "detoure" and part_transparente(im) < 0.10:
        r.erreurs.append(f"{nom} : moins de 10 % de pixels transparents, le fond n'est pas détouré")
    if type_ == "medaille" and part_transparente(im) < 0.05:
        r.erreurs.append(f"{nom} : fond non transparent")
    if type_ in ("grain", "sol"):
        visible, bords, voisins = couture_visible(im)
        if visible:
            r.erreurs.append(
                f"{nom} : couture visible (bords opposés {bords:.1f}/255 contre {voisins:.1f} entre voisins), texture non tuilable"
            )
    if type_ == "panorama":
        visible, bords, voisins = couture_visible(im, horizontal=True, vertical=False)
        if visible:
            r.erreurs.append(f"{nom} : raccord gauche/droite visible ({bords:.1f}/255 contre {voisins:.1f} entre voisins)")
        if im.mode not in ("RGB", "L"):
            r.erreurs.append(f"{nom} : mode {im.mode}, RGB attendu")
    if type_ == "nuage":
        if part_transparente(im) < 0.30:
            r.erreurs.append(f"{nom} : moins de 30 % de pixels transparents, le sprite n'est pas détouré")
        a = im.getchannel("A")
        w, h = im.size
        bord = [a.getpixel((x, 0)) for x in range(w)] + [a.getpixel((x, h - 1)) for x in range(w)]
        bord += [a.getpixel((0, y)) for y in range(h)] + [a.getpixel((w - 1, y)) for y in range(h)]
        if max(bord) > 8:
            r.erreurs.append(f"{nom} : le nuage touche le bord du cadre (alpha {max(bord)}), il sera coupé en billboard")
    if type_ == "fond":
        lum = luminance_p95_tiers_gauche(im)
        c = contraste_blanc(lum)
        if nom.endswith("_sombre.jpg"):
            if c < CONTRASTE_MIN:
                r.erreurs.append(f"{nom} : tiers gauche trop clair, contraste du blanc {c:.1f}:1 (minimum {CONTRASTE_MIN}:1)")
        elif c < 3.0:
            r.avertissements.append(f"{nom} : tiers gauche clair (contraste du blanc {c:.1f}:1) ; la version _sombre doit corriger")
        if im.mode not in ("RGB", "L"):
            r.erreurs.append(f"{nom} : mode {im.mode}, RGB attendu")


def lire_provenance(dossier: Path, r: Resultat) -> dict[str, dict[str, str]]:
    chemin = dossier / "PROVENANCE.csv"
    if not chemin.exists():
        r.erreurs.append("PROVENANCE.csv absent")
        return {}
    with chemin.open(encoding="utf-8", newline="") as f:
        lecteur = csv.DictReader(f, delimiter=";")
        if lecteur.fieldnames != COLONNES_PROVENANCE:
            r.erreurs.append(f"PROVENANCE.csv : colonnes {lecteur.fieldnames}, attendu {COLONNES_PROVENANCE}")
            return {}
        lignes = {}
        for ligne in lecteur:
            lignes[ligne["fichier"]] = ligne
    return lignes


def valider(dossier: Path) -> Resultat:
    r = Resultat()
    if not dossier.is_dir():
        r.erreurs.append(f"dossier introuvable : {dossier}")
        return r
    fichiers = sorted(p for p in dossier.iterdir() if p.is_file() and p.name != "PROVENANCE.csv")
    provenance = lire_provenance(dossier, r)
    for p in fichiers:
        nom = p.name
        if not NOM_GENERAL.match(nom):
            r.erreurs.append(f"{nom} : nom non conforme à ui_<ecran>_<nom>[_LxH].<jpg|png|svg>")
            continue
        regle = next(((t, d) for motif, t, d in REGLES if motif.match(nom)), None)
        if regle is None:
            r.erreurs.append(f"{nom} : nom conforme au motif général mais absent du brief (voir §5)")
            continue
        avant = len(r.erreurs)
        type_, dims = regle
        if type_ == "icone":
            verifier_svg(p, r)
        else:
            assert dims is not None
            verifier_image(p, type_, dims, r)
        ligne = provenance.get(nom)
        if ligne is None:
            r.erreurs.append(f"{nom} : absent de PROVENANCE.csv")
        else:
            for col in ("outil_et_version", "date", "prompt_complet", "image_de_reference_utilisee"):
                if not ligne.get(col, "").strip():
                    r.erreurs.append(f"{nom} : PROVENANCE.csv, colonne « {col} » vide")
            if ligne.get("image_de_reference_utilisee", "").strip().lower().startswith("oui"):
                r.avertissements.append(f"{nom} : image de référence utilisée ({ligne['image_de_reference_utilisee']}), à contrôler (droits)")
        if len(r.erreurs) == avant:
            r.valides.append(p)
    for nom in provenance:
        if not (dossier / nom).exists():
            r.avertissements.append(f"PROVENANCE.csv : ligne pour {nom}, fichier absent")
    return r


def integrer(dossier: Path, r: Resultat) -> list[Path]:
    """Copie les fichiers valides : `ui_*` vers assets/ui/, `tex_*` vers assets/tex/ ; un PROVENANCE.csv par dossier."""
    prov = lire_provenance(dossier, Resultat())
    touches: list[Path] = []
    for prefixe, dest in DESTINATIONS.items():
        fichiers = [p for p in r.valides if p.name.startswith(prefixe)]
        if not fichiers:
            continue
        dest.mkdir(parents=True, exist_ok=True)
        chemin = dest / "PROVENANCE.csv"
        existant: dict[str, dict[str, str]] = {}
        if chemin.exists():
            with chemin.open(encoding="utf-8", newline="") as f:
                existant = {l["fichier"]: l for l in csv.DictReader(f, delimiter=";")}
        for p in fichiers:
            shutil.copy2(p, dest / p.name)
            existant[p.name] = prov[p.name]
        with chemin.open("w", encoding="utf-8", newline="") as f:
            w = csv.DictWriter(f, fieldnames=COLONNES_PROVENANCE, delimiter=";")
            w.writeheader()
            for nom in sorted(existant):
                w.writerow(existant[nom])
        touches.append(dest)
    return touches


def main() -> int:
    # Console Windows (cp1252) : sans cela, les accents du rapport sortent en caractères de remplacement.
    for flux in (sys.stdout, sys.stderr):
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("dossier", nargs="?", type=Path, default=DOSSIER_DEFAUT)
    ap.add_argument("--integrer", action="store_true", help="copie les fichiers valides dans assets/ui/ ou assets/tex/")
    ap.add_argument("--droits-confirmes", action="store_true", help="Mathis a confirmé par écrit les droits d'usage des images générées")
    a = ap.parse_args()
    r = valider(a.dossier)
    for e in r.erreurs:
        print(f"ERREUR  {e}")
    for w in r.avertissements:
        print(f"AVERT.  {w}")
    print(f"{len(r.valides)} fichier(s) valide(s), {len(r.erreurs)} erreur(s), {len(r.avertissements)} avertissement(s).")
    print("Rappel : l'absence de texte, de marque, de visage et de pastiche n'est PAS contrôlée ici ; relecture humaine obligatoire.")
    if a.integrer:
        if not a.droits_confirmes:
            print("Intégration refusée : droits d'usage non confirmés (--droits-confirmes).")
            return 2
        dossiers = integrer(a.dossier, r)
        print(f"{len(r.valides)} fichier(s) copié(s) dans {', '.join(str(d) for d in dossiers)}. Reste : classer dans tools/audit_assets.py.")
    return 1 if r.erreurs else 0


if __name__ == "__main__":
    sys.exit(main())
