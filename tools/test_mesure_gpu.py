import unittest

from mesure_gpu import METRIQUES, plan, resume, tableau, verifier


def rapport(p50, type_carte="DiscreteGpu", nombre=500):
    return {
        "gpu": {"name": "carte", "type": type_carte},
        "frames": {"count": nombre, **{k: p50 for k in METRIQUES}},
        "memory": {"assets_images_mib": 100.0},
        "gpu_passes_ms": [{"name": "opaque", "ms": p50 / 2}],
    }


class Mesure(unittest.TestCase):
    def test_plan_chauffe_puis_paires_alternees(self):
        self.assertEqual(plan(1)[:2], [("A", True), ("B", True)])
        self.assertEqual("".join(v for v, c in plan(2) if not c), "ABBAABBA")

    def test_refuse_la_carte_logicielle_et_les_erreurs(self):
        verifier(rapport(10.0), "", False)
        for r, journal in ((rapport(10.0, "Cpu"), ""), (rapport(10.0, nombre=20), ""),
                           (rapport(10.0), "ERROR failed to process shader")):
            with self.assertRaises(ValueError):
                verifier(r, journal, False)
        verifier(rapport(10.0, "Cpu", 3), "", True)

    def test_resume_en_medianes_et_rapport_au_temoin(self):
        r = resume([("A", rapport(8.0)), ("B", rapport(10.0)), ("B", rapport(12.0)), ("A", rapport(8.0))])
        self.assertEqual(r["A"]["p50_ms"], 8.0)
        self.assertEqual(r["B"]["p50_ms"], 11.0)
        self.assertEqual(r["A"]["passes_gpu_ms"], {"opaque": 4.0})
        self.assertAlmostEqual(r["A_sur_B"]["p50_ms"], 8 / 11)
        self.assertIn("| sol | p50_ms | 8.00 | 11.00 | 0.727 |", tableau({"sol": r}))


if __name__ == "__main__":
    unittest.main()
