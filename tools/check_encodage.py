#!/usr/bin/env python3
"""Garde-fou d'encodage : détecte le mojibake (UTF-8 relu en ANSI puis réécrit) et les BOM dans les sources.

Cause historique : une réécriture PowerShell 5.1 (`Get-Content` + `Set-Content -Encoding utf8`) avait transformé
« Journée » en « JournÃ©e » dans `menu.rs` (réparé par #266). Ce script échoue si un fichier texte suivi par Git
contient un motif de double encodage ou commence par un BOM.

Usage : python tools/check_encodage.py
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXTENSIONS = {".rs", ".wesl", ".toml", ".py", ".md", ".yml", ".yaml", ".json", ".csv", ".txt", ".ps1"}
# « Ã » suivi d'un caractère de contrôle ou de ponctuation latine-1 : signature d'un « é », « è », « à »… double-encodé ;
# « â€ » : tiret, guillemet ou apostrophe typographique double-encodés.
MOJIBAKE = re.compile("Ã[\u0080-¿‘-›ŒœŠšŸŽžƒˆ˜]|â€")
# Fichiers qui citent volontairement ces motifs (ce script, les rapports d'audit).
EXEMPTS = {"tools/check_encodage.py", "docs/CONTRE-AUDIT-NG-V2.md", "docs/RECETTE-NG-V2.md"}


def tracked() -> list[str]:
    out = subprocess.check_output(["git", "ls-files"], cwd=ROOT, text=True, encoding="utf-8")
    return [p for p in out.splitlines() if Path(p).suffix.lower() in EXTENSIONS]


def main() -> int:
    problemes: list[str] = []
    for rel in tracked():
        if rel in EXEMPTS or rel.startswith("vendor/"):
            continue
        p = ROOT / rel
        if not p.is_file():
            continue
        data = p.read_bytes()
        if data.startswith(b"\xef\xbb\xbf") and p.suffix.lower() in {".rs", ".wesl", ".toml", ".py", ".yml", ".yaml"}:
            problemes.append(f"{rel} : BOM UTF-8 en tête")
        try:
            txt = data.decode("utf-8")
        except UnicodeDecodeError as e:
            problemes.append(f"{rel} : UTF-8 invalide ({e.reason} à l'octet {e.start})")
            continue
        n = len(MOJIBAKE.findall(txt))
        if n:
            problemes.append(f"{rel} : {n} séquence(s) de mojibake")
    if problemes:
        print("ERREUR: problèmes d'encodage :", file=sys.stderr)
        for q in problemes:
            print(f"  {q}", file=sys.stderr)
        return 1
    print("OK: encodage UTF-8 sain (aucun mojibake, aucun BOM dans les sources)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
