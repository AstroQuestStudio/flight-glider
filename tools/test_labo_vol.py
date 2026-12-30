"""Tests indépendants du moteur. À lancer avec python -B tools/test_labo_vol.py."""
import math
import random
import unittest

import labo_vol as lab
import preuve_foret


class Fenetre(unittest.TestCase):
    def test_sauts_et_retours(self):
        cache = {}
        rng = random.Random(301226)
        old = None
        for i in range(4000):
            if old is None or i % 23 == 0:
                x, y = rng.randrange(-90, 90), rng.randrange(-90, 90)
            else:
                x, y = old[0] + rng.randrange(-2, 3), old[1] + rng.randrange(-2, 3)
            keep = (0 if old is None else
                    max(0, 8 - abs(x - old[0])) * max(0, 8 - abs(y - old[1])))
            changed = lab.refresh(cache, (x, y), {})
            self.assertEqual(len(changed), 64 - keep)
            self.assertEqual(len(cache), 64)
            self.assertEqual(set(cache.values()), {((i, j), 0)
                             for i in range(x - 4, x + 4) for j in range(y - 4, y + 4)})
            old = (x, y)

    def test_arrivees_independantes_du_mouvement(self):
        cache = {}
        lab.refresh(cache, (0, 0), {})
        self.assertFalse(lab.refresh(cache, (0, 0), {(4, 0): 1}))
        self.assertEqual(lab.refresh(cache, (0, 0), {(-4, 0): 1}), {(-4, 0)})
        self.assertEqual(len(lab.refresh(cache, (1, 0), {(-4, 0): 1, (4, 0): 2})), 8)
        self.assertIn(((4, 0), 2), cache.values())

    def test_octets_et_queue_de_mips(self):
        self.assertEqual(lab.window_bytes(0), 0)
        self.assertEqual(lab.window_bytes(64), 2796216 + 4194304)
        self.assertEqual(lab.window_bytes(8), 873976)
        self.assertEqual(lab.window_bytes(15), 1638544)
        self.assertGreater(lab.window_bytes(8) * 8, lab.window_bytes(64))
        for bad in (-1, 65):
            with self.assertRaises(ValueError):
                lab.window_bytes(bad)


class Routes(unittest.TestCase):
    def test_bords_hauteur_et_marge(self):
        data = {(0, 0)}
        for x, z, initially, expected in [
            (-2250, 0, False, False), (-2249.99, 0, False, True),
            (250, 2500, False, False), (250, -2499, False, True),
            (-2550, 0, True, True), (-2550.01, 0, True, False),
        ]:
            for fast in (True, False):
                new, _, _ = lab.road_step(data, data if initially else set(), (x, 250, z), fast)
                self.assertEqual(bool(new), expected)

    def test_rejeu_contre_scan_y_compris_ex_aequo(self):
        rng = random.Random(123)
        data = {(x, y) for x in range(-20, 20) for y in range(-20, 20)}
        placed = set()
        for i in range(350):
            if i % 7 == 0:
                pos = (0, 0, 0)
            else:
                pos = (rng.uniform(-12000, 12000), rng.uniform(-12000, 12000),
                       rng.uniform(-200, 3200))
            a = lab.road_step(data, placed, pos, False)
            b = lab.road_step(data, placed, pos, True)
            self.assertEqual(a[:2], b[:2])
            self.assertLessEqual(b[2], 121)
            placed = a[0]

    def test_carte_minuscule(self):
        data = {(0, 0)}
        self.assertLess(lab.road_step(data, set(), (12, 12, 0), False)[2],
                        lab.road_step(data, set(), (12, 12, 0), True)[2])


class Ciel(unittest.TestCase):
    def test_tous_les_codes(self):
        previous = -1
        for q in range(65505):
            z = lab.decode(q)
            self.assertGreater(z, previous)
            self.assertEqual(lab.encode(z), q)
            previous = z
        self.assertEqual(previous, 80000)
        for q in range(65505, 65536):
            with self.assertRaises(ValueError):
                lab.decode(q)

    def test_milieux_et_limites(self):
        for q in range(65504):
            a, b = lab.decode(q), lab.decode(q + 1)
            mid = (a + b) / 2
            self.assertEqual(lab.encode(mid - 1e-6), q)
            self.assertEqual(lab.encode(mid), q + 1)
            self.assertLessEqual(abs(lab.decode(lab.encode(mid)) - mid), 1.0)
        for bad in (-1, 80001, math.inf, math.nan):
            with self.assertRaises(ValueError):
                lab.encode(bad)

    def test_scene_proche_plus_exigeante(self):
        d = lab.clouds()
        self.assertLess(d["z_min_200m"]["segments"]["erreur_px_modele"], .10)
        self.assertGreater(d["z_min_80m"]["segments"]["erreur_px_modele"], .25)


class Vegetation(unittest.TestCase):
    def test_atlas_avec_mips(self):
        views = 24 * 64
        self.assertEqual(lab.atlas(128, 128), views * (128**2 + 64**2 + 32**2 + 16**2 + 8**2 + 4**2) * 2)
        self.assertEqual(lab.atlas(128, 128) - lab.atlas(128, 64), 24 * 1024**2)
        self.assertEqual(lab.atlas(128, 128) - lab.atlas(64, 64), 48 * 1024**2)

    def test_sensibilite_au_recentrage(self):
        r = lab.tree_origin(301226)
        self.assertGreater(r["changement_de_choix_modele_f64"], 0)
        self.assertLess(r["changement_de_choix_modele_f64"], r["arbres_dans_bande"])


class PreuveForet(unittest.TestCase):
    @staticmethod
    def exemple(**kwargs):
        p = dict(schema="fg.forest.1", ready_frame=15, first_sample=75, last_sample=274,
                 timed_out=False, sampled_frames=200, frames_with_draws=200, min_instances=658,
                 max_instances=658, unready_frames=0, skipped_draws=0,
                 input_id="fixture", view_id="cam1", population_id="arbres1")
        p.update(kwargs)
        return {"frames": {"count": 200}, "forest_proof": p}

    def test_paire_positive(self):
        preuve_foret.verifier_paire(self.exemple(), self.exemple())

    def test_rejet_absence_ou_preuve_partielle(self):
        for d in ({}, {"frames": {"count": 200}}, self.exemple(ready_frame=16),
                  self.exemple(timed_out=True), self.exemple(last_sample=278),
                  self.exemple(sampled_frames=199), self.exemple(frames_with_draws=199),
                  self.exemple(unready_frames=1), self.exemple(skipped_draws=1),
                  self.exemple(min_instances=0), self.exemple(min_instances=True),
                  self.exemple(population_id=""), self.exemple(schema="inconnu")):
            with self.subTest(d=d), self.assertRaises(ValueError):
                preuve_foret.verifier_rapport(d)

    def test_rejet_scene_differente(self):
        for param in (dict(input_id="autre"), dict(view_id="cam2"),
                      dict(population_id="arbres2"), dict(max_instances=800)):
            with self.subTest(param=param), self.assertRaises(ValueError):
                preuve_foret.verifier_paire(self.exemple(), self.exemple(**param))


if __name__ == "__main__":
    unittest.main()
