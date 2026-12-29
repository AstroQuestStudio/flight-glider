"""Contrôles hors GPU du protocole A/B. Aucune mesure du moteur ici."""
import argparse
import contextlib
import io
import json
import math
import os
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch

import bench_herbe_ab as banc


def exemple(nom="essai", api="Vulkan"):
    return {
        "label": nom, "resolution": [1280, 720], "seed": banc.GRAINE,
        "glider": "ask21", "site": "data/mnt", "quality": "moyen", "aa": "smaa-haut",
        "memory": {"terrain_chunks": 12}, "load": {"terrain_ready_ms": 1321},
        "gpu": {"name": "carte fictive", "type": "IntegratedGpu", "backend": api, "driver": "test"},
        "frames": {"count": 550, "duration_s": 12, "p50_ms": 20, "p95_ms": 24,
                   "p99_ms": 27, "low_1pct_fps": 30},
    }


class TestBanc(unittest.TestCase):
    def test_oracle_grilles(self):
        # Arrondir comme les calculs f32 Rust. Les données de référence sont indépendantes du GPU.
        def f32(v):
            return struct.unpack("f", struct.pack("f", v))[0]

        for serre in (0.7, 1.0, 2.5):
            candidats = blocs = 0
            for ecart, rayon in ((0.072, 13), (0.25, 38), (0.75, 105)):
                n = math.ceil(f32(2 * rayon / f32(f32(ecart) * f32(serre)))) + 1
                original = ((i, j) for j in range(n) for i in range(n))
                for debut in range(0, n * n, 4096):
                    blocs += 1
                    for local in range(4096):
                        rang = debut + local
                        if rang < n * n:
                            self.assertEqual((rang % n, rang // n), next(original))
                            candidats += 1
                self.assertIsNone(next(original, None))
            if serre == 1.0:
                self.assertEqual((candidats, blocs), (303755, 76))
                self.assertEqual(candidats * (5 * 12 + 9 * 4), 29160480)
                self.assertEqual(4096 * (5 * 12 + 9 * 2), 319488)

    def test_faux_positifs(self):
        marque = "FG_HERBE_VISIBLE mode=1 candidats=303755 entites=76"

        def controle(d, log=marque):
            banc.verifier(d, log, "essai", "vulkan", 1, [1280, 720], 12)

        controle(exemple())
        for log in ("", marque.replace("mode=1", "mode=0"), marque.replace("76", "3"),
                    marque + "\nShader compilation failed"):
            with self.subTest(log=log), self.assertRaises(ValueError):
                controle(exemple(), log)
        for cle, champ, valeur in (("gpu", "backend", "Dx12"), ("gpu", "type", "Cpu"),
                                    ("load", "terrain_ready_ms", None), ("memory", "terrain_chunks", 0),
                                    ("frames", "count", 20), ("frames", "p99_ms", math.nan)):
            d = exemple()
            d[cle][champ] = valeur
            with self.subTest(champ=champ), self.assertRaises(ValueError):
                controle(d)

    def test_gains_signes(self):
        a, b = exemple(), exemple()
        b["frames"].update(p50_ms=14, p95_ms=18, low_1pct_fps=36)
        resultats = banc.resume([("A", a), ("B", b), ("B", b), ("A", a)])
        self.assertEqual(resultats["p95_ms"]["gains_paires_pct"], [25, 25])
        self.assertEqual(resultats["low_1pct_fps"]["gain_median_pct"], 20)
        with self.assertRaises(ValueError):
            banc.resume([("A", a), ("A", a)] * 2)

    def test_execution_simulee_avec_journaux(self):
        def lancer(cmd, *, env, stdout, **kwargs):
            api = env.get("WGPU_BACKEND", "vulkan")
            mode = env.get("FG_HERBE_BLOCS")
            if mode is not None:
                n = 76 if mode == "1" else 3
                stdout.write(f"FG_HERBE_VISIBLE mode={mode} candidats=303755 entites={n}\n".encode())
            nom = cmd[cmd.index("--bench-nom") + 1]
            Path(cmd[cmd.index("--bench-out") + 1]).write_text(json.dumps(exemple(nom, api)))

        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()):
            racine = Path.cwd()
            try:
                os.chdir(tmp)
                Path("data/mnt").mkdir(parents=True)
                Path("fictif").write_bytes(b"test")
                Path("candidat").write_bytes(b"autre")
                for mode in ("api", "herbe", "foret"):
                    args = argparse.Namespace(exe="fictif", sortie=mode, test=mode, backend="auto",
                                              res="1280x720", secondes=12, cycles=3, profil=False)
                    args.exe_b = "candidat" if mode == "foret" else None
                    args.rayon, args.cam_fixe = 1800, [0, 0, 150, 135, -12]
                    with patch.object(banc.subprocess, "run", side_effect=lancer) as run:
                        banc.comparer(args)
                        self.assertEqual(run.call_count, 14)
                    bilan = json.loads((Path(mode) / "bilan.json").read_text(encoding="utf-8"))
                    p95 = bilan["gains_positifs_si_B_meilleur"]["p95_ms"]
                    self.assertEqual(p95["gains_paires_pct"], [0] * 6)
                    with self.assertRaises(FileExistsError):
                        banc.comparer(args)
            finally:
                os.chdir(racine)


if __name__ == "__main__":
    unittest.main()
