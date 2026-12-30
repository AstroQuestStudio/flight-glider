"""Lecture du journal de `tools/hors_carte/cout_shaders.py` (sans pilote ni carte)."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "hors_carte"))
import cout_shaders  # noqa: E402

JOURNAL = """[couche] module bb 7
[couche] debut
[couche] etage 1 aa vertex
[couche] etage 16 bb fragment
Vertex Shader as ESGS:
*** SHADER STATS ***
Instructions: 20
********************
Pixel Shader:
*** SHADER STATS ***
Instructions: 900
VMEM: 12
Latency: 4000
********************
[couche] fin graphique 1f
[couche] nom 1f pbr_opaque_mesh_pipeline
"""


class CoutShaders(unittest.TestCase):
    def test_chaque_etage_est_rattache_a_son_pipeline_et_a_son_effet(self):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            (d / "modules").mkdir()
            (d / "modules" / "7.spv").write_bytes(b"\x00revetements\x00main\x00")
            (d / "run.log").write_text(JOURNAL)
            resume = cout_shaders.resumer(cout_shaders.lire(d))
        pixels = resume["pbr_opaque_mesh_pipeline | sol | pixels"]
        self.assertEqual((pixels["instructions"], pixels["lectures_memoire"]), (900, 12))
        self.assertEqual(resume["pbr_opaque_mesh_pipeline | sol | sommets"]["instructions"], 20)
        self.assertIn("900", cout_shaders.tableau(resume, None))
        temoin = {k: {**v, "instructions": 1000} for k, v in resume.items()}
        self.assertIn("1000 → 900", cout_shaders.tableau(resume, temoin))


if __name__ == "__main__":
    unittest.main()
