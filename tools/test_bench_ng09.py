"""Tests du script de banc NG-09 (`tools/bench_ng09.py`) : agrégation de passages, verdict 60 i/s, barrière de p99 et rendu du
rapport. Ils n'exécutent PAS le binaire du jeu : ils s'appuient sur les JSON mesurés déjà enregistrés dans `docs/mesures`.

Lancer : `python -m unittest tools.test_bench_ng09`."""

from __future__ import annotations

import copy
import json
import tempfile
import unittest
from pathlib import Path

from tools import bench_ng09 as b

MESURES = Path(__file__).resolve().parent.parent / "docs" / "mesures"


def charger(nom: str) -> dict:
    return json.loads((MESURES / nom).read_text(encoding="utf-8"))


def avec_p99(rapport: dict, p99: float) -> dict:
    r = copy.deepcopy(rapport)
    r["frames"]["p99_ms"] = p99
    return r


class Agregation(unittest.TestCase):
    def test_un_seul_passage_ne_donne_aucune_plage(self) -> None:
        r = charger("ng09-corbas-sol-froid.json")
        s = b.agreger([r])
        self.assertEqual(s["n"], 1)
        self.assertEqual(s["p99_ms"]["min"], s["p99_ms"]["max"])
        self.assertEqual(b.plage(s["p99_ms"]), f"{r['frames']['p99_ms']:.2f}")

    def test_la_mediane_et_la_plage_de_plusieurs_passages(self) -> None:
        r = charger("ng09-corbas-sol-froid.json")
        s = b.agreger([avec_p99(r, 18.0), avec_p99(r, 22.0), avec_p99(r, 20.0)])
        self.assertEqual(s["n"], 3)
        self.assertEqual(s["p99_ms"], {"median": 20.0, "min": 18.0, "max": 22.0})
        self.assertEqual(b.plage(s["p99_ms"]), "20.00 [18.00-22.00]")

    def test_aucun_passage_est_une_erreur(self) -> None:
        with self.assertRaises(ValueError):
            b.agreger([])


class Verdict(unittest.TestCase):
    def test_objectif_60_ips_atteint_aux_seuils(self) -> None:
        self.assertEqual(b.verdict_60_ips(16.0, 19.9), "atteint")
        self.assertEqual(b.verdict_60_ips(b.OBJECTIF_60_P95_MS, b.OBJECTIF_60_P99_MS), "atteint")

    def test_le_verdict_dit_lequel_des_seuils_manque_avec_sa_valeur(self) -> None:
        self.assertIn("p99 26.20 > 20.00 ms", b.verdict_60_ips(11.0, 26.2))
        self.assertNotIn("p95", b.verdict_60_ips(11.0, 26.2))
        v = b.verdict_60_ips(18.0, 30.0)
        self.assertTrue(v.startswith("non atteint") and "p95 18.00" in v and "p99 30.00" in v, v)

    def test_les_mesures_reelles_du_depot_sont_jugees_sur_le_p99_pas_sur_la_moyenne(self) -> None:
        # Le banc du 254 de l'audit : cadence moyenne élevée mais p99 au-dessus de 20 ms => l'objectif n'est pas atteint.
        r = charger("ng09-corbas-sol-froid.json")
        s = b.agreger([r])
        self.assertGreater(r["frames"]["avg_fps"], 60.0)
        v = b.verdict_60_ips(s["p95_ms"]["median"], s["p99_ms"]["median"])
        self.assertEqual(v.startswith("atteint"), r["frames"]["p99_ms"] <= 20.0 and r["frames"]["p95_ms"] <= b.OBJECTIF_60_P95_MS)


class Barriere(unittest.TestCase):
    def test_seuls_les_scenarios_au_dessus_du_seuil_sont_signales(self) -> None:
        r = charger("ng09-corbas-sol-froid.json")
        stats = {"a": b.agreger([avec_p99(r, 15.0)]), "b": b.agreger([avec_p99(r, 25.0)])}
        self.assertEqual(b.barriere_p99(stats, 20.0), ["b"])
        self.assertEqual(b.barriere_p99(stats, 30.0), [])

    def test_la_barriere_juge_la_mediane_pas_le_pire_passage(self) -> None:
        r = charger("ng09-corbas-sol-froid.json")
        stats = {"a": b.agreger([avec_p99(r, 15.0), avec_p99(r, 16.0), avec_p99(r, 40.0)])}
        self.assertEqual(b.barriere_p99(stats, 20.0), [])


class Rapport(unittest.TestCase):
    def rendre(self, stats: dict | None = None) -> str:
        reports = [charger(n) for n in ("ng09-corbas-sol-froid.json", "ng09-corbas-sol-chaud.json")]
        with tempfile.TemporaryDirectory() as d:
            sortie = Path(d) / "banc.md"
            b.render_markdown(reports, sortie, stats)
            return sortie.read_text(encoding="utf-8")

    def test_le_rapport_dit_ce_que_froid_veut_dire_et_ne_veut_pas_dire(self) -> None:
        md = self.rendre()
        self.assertIn("Sens de « froid »", md)
        self.assertIn("ne prouve **pas** un cache du système d'exploitation froid", md)

    def test_un_seul_passage_est_signale_comme_sans_dispersion(self) -> None:
        md = self.rendre()
        self.assertIn("médiane de 1 passage(s)", md)
        self.assertIn("aucune plage", md)

    def test_plusieurs_passages_affichent_la_plage_et_le_verdict(self) -> None:
        r = charger("ng09-corbas-sol-froid.json")
        c = charger("ng09-corbas-sol-chaud.json")
        stats = {
            r["label"]: b.agreger([avec_p99(r, 18.0), avec_p99(r, 22.0)]),
            c["label"]: b.agreger([c, c]),
        }
        md = self.rendre(stats)
        self.assertIn("médiane de 2 passage(s)**, suivie de la plage [min-max]", md)
        self.assertIn("20.00 [18.00-22.00]", md)
        self.assertIn("## Objectif 60 i/s (CA-28)", md)

    def test_le_rapport_est_en_utf8_sans_mojibake(self) -> None:
        md = self.rendre()
        # Échappements : écrire les séquences en clair ferait signaler ce fichier par le contrôle d'encodage.
        for suspect in (chr(0xC3), chr(0xE2) + chr(0x20AC), chr(0xFFFD)):
            self.assertNotIn(suspect, md)


if __name__ == "__main__":
    unittest.main()
