"""Tests du validateur de livraison d'images 2D : `python -m unittest tools.test_valider_livraison_ui`."""

import csv
import tempfile
import unittest
from pathlib import Path

from PIL import Image

from tools import valider_livraison_ui as v

SVG_OK = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" '
    'stroke-width="1.75" stroke-linecap="round"><path d="M3 8h11a3 3 0 1 0-3-3"/></svg>'
)


def ecrire_provenance(d: Path, noms: list[str]) -> None:
    with (d / "PROVENANCE.csv").open("w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, delimiter=";")
        w.writerow(v.COLONNES_PROVENANCE)
        for n in noms:
            w.writerow([n, "Outil 1.0", "2026-12-17", "prompt", "non", ""])


class ValidateurTest(unittest.TestCase):
    def livraison(self, fichiers: dict[str, object], avec_provenance: bool = True) -> v.Resultat:
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            for nom, contenu in fichiers.items():
                if isinstance(contenu, Image.Image):
                    contenu.save(d / nom, quality=85)
                else:
                    (d / nom).write_text(str(contenu), encoding="utf-8")
            if avec_provenance:
                ecrire_provenance(d, list(fichiers))
            return v.valider(d)

    def test_une_livraison_correcte_passe(self):
        r = self.livraison(
            {
                "ui_accueil_cumulus_3840x2160_sombre.jpg": Image.new("RGB", (3840, 2160), (20, 28, 40)),
                "ui_icone_vent.svg": SVG_OK,
            }
        )
        self.assertEqual(r.erreurs, [])
        self.assertEqual(len(r.valides), 2)

    def test_un_fond_sombre_dont_le_tiers_gauche_est_clair_est_refuse(self):
        r = self.livraison({"ui_accueil_aube_3840x2160_sombre.jpg": Image.new("RGB", (3840, 2160), (240, 240, 240))})
        self.assertTrue(any("contraste" in e for e in r.erreurs), r.erreurs)

    def test_les_mauvaises_dimensions_sont_refusees(self):
        r = self.livraison({"ui_accueil_vallee_3840x2160.jpg": Image.new("RGB", (1920, 1080), (20, 28, 40))})
        self.assertTrue(any("dimensions" in e for e in r.erreurs), r.erreurs)

    def test_une_image_detouree_doit_etre_transparente(self):
        r = self.livraison({"ui_hangar_biplace_ecole_1600x900.png": Image.new("RGBA", (1600, 900), (200, 30, 30, 255))})
        self.assertTrue(any("détouré" in e for e in r.erreurs), r.erreurs)

    def test_un_grain_aux_bords_differents_n_est_pas_tuilable(self):
        im = Image.new("RGBA", (512, 512), (0, 0, 0, 255))
        im.paste((255, 255, 255, 255), (256, 0, 512, 512))
        r = self.livraison({"ui_fond_grain_512x512.png": im})
        self.assertTrue(any("tuilable" in e for e in r.erreurs), r.erreurs)

    def test_un_grain_uniforme_est_tuilable(self):
        r = self.livraison({"ui_fond_grain_512x512.png": Image.new("RGBA", (512, 512), (128, 128, 128, 40))})
        self.assertEqual(r.erreurs, [])

    def test_une_icone_avec_script_couleur_et_mauvais_viewbox_est_refusee(self):
        svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><script>x</script><path stroke="#ff0000" stroke-width="3"/></svg>'
        r = self.livraison({"ui_icone_thermique.svg": svg})
        for motif in ("viewBox", "<script", "currentColor", "couleurs", "épaisseur"):
            self.assertTrue(any(motif in e for e in r.erreurs), (motif, r.erreurs))

    def test_l_espace_de_noms_svg_n_est_pas_un_lien_externe(self):
        r = self.livraison({"ui_icone_vent.svg": SVG_OK})
        self.assertFalse(any("http" in e for e in r.erreurs), r.erreurs)

    def test_une_extension_trompeuse_est_refusee(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            Image.new("RGB", (800, 450)).save(d / "ui_briefing_meteo_ciel_clair_800x450.jpg", format="PNG")
            ecrire_provenance(d, ["ui_briefing_meteo_ciel_clair_800x450.jpg"])
            r = v.valider(d)
        self.assertTrue(any("extension trompeuse" in e for e in r.erreurs), r.erreurs)

    def test_la_provenance_est_obligatoire_et_doit_etre_remplie(self):
        r = self.livraison({"ui_icone_vent.svg": SVG_OK}, avec_provenance=False)
        self.assertTrue(any("PROVENANCE.csv absent" in e for e in r.erreurs), r.erreurs)
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            (d / "ui_icone_vent.svg").write_text(SVG_OK, encoding="utf-8")
            with (d / "PROVENANCE.csv").open("w", encoding="utf-8", newline="") as f:
                w = csv.writer(f, delimiter=";")
                w.writerow(v.COLONNES_PROVENANCE)
                w.writerow(["ui_icone_vent.svg", "", "2026-12-17", "", "non", ""])
            r = v.valider(d)
        self.assertTrue(any("outil_et_version" in e for e in r.erreurs), r.erreurs)
        self.assertTrue(any("prompt_complet" in e for e in r.erreurs), r.erreurs)

    def test_un_nom_hors_brief_est_refuse(self):
        r = self.livraison({"ui_divers_truc_100x100.png": Image.new("RGB", (100, 100))})
        self.assertTrue(any("absent du brief" in e for e in r.erreurs), r.erreurs)

    def test_une_texture_de_sol_avec_couture_est_refusee_et_sans_couture_acceptee(self):
        bruit = Image.effect_noise((1024, 1024), 20).convert("RGB")
        r = self.livraison({"tex_sol_herbe_1024x1024.jpg": bruit})
        self.assertEqual(r.erreurs, [], "un bruit uniforme n'a pas de couture")
        moitie = Image.new("RGB", (1024, 1024), (10, 10, 10))
        moitie.paste((240, 240, 240), (512, 0, 1024, 1024))
        r = self.livraison({"tex_sol_herbe_1024x1024.jpg": moitie})
        self.assertTrue(any("couture" in e for e in r.erreurs), r.erreurs)

    def test_un_panorama_de_ciel_doit_se_raccorder_a_gauche_et_a_droite(self):
        ok = Image.new("RGB", (4096, 2048), (90, 140, 200))
        r = self.livraison({"tex_ciel_cumulus_4096x2048.jpg": ok})
        self.assertEqual(r.erreurs, [])
        deux = Image.new("RGB", (4096, 2048), (20, 20, 20))
        deux.paste((240, 240, 240), (2048, 0, 4096, 2048))
        r = self.livraison({"tex_ciel_cumulus_4096x2048.jpg": deux})
        self.assertTrue(any("raccord" in e for e in r.erreurs), r.erreurs)

    def test_un_sprite_de_nuage_ne_doit_pas_toucher_le_bord_du_cadre(self):
        bon = Image.new("RGBA", (512, 512), (255, 255, 255, 0))
        bon.paste((255, 255, 255, 255), (150, 180, 360, 330))
        self.assertEqual(self.livraison({"tex_nuage_cumulus_512x512.png": bon}).erreurs, [])
        coupe = Image.new("RGBA", (512, 512), (255, 255, 255, 0))
        coupe.paste((255, 255, 255, 255), (0, 180, 360, 330))
        r = self.livraison({"tex_nuage_cumulus_512x512.png": coupe})
        self.assertTrue(any("touche le bord" in e for e in r.erreurs), r.erreurs)
        plein = Image.new("RGBA", (512, 512), (255, 255, 255, 255))
        r = self.livraison({"tex_nuage_cumulus_512x512.png": plein})
        self.assertTrue(any("détouré" in e for e in r.erreurs), r.erreurs)

    def test_l_integration_range_par_famille_et_ecrit_la_provenance(self):
        with tempfile.TemporaryDirectory() as tmp:
            d, dest = Path(tmp) / "livraison", Path(tmp) / "assets"
            d.mkdir()
            (d / "ui_icone_vent.svg").write_text(SVG_OK, encoding="utf-8")
            nuage = Image.new("RGBA", (512, 512), (255, 255, 255, 0))
            nuage.paste((255, 255, 255, 255), (150, 180, 360, 330))
            nuage.save(d / "tex_nuage_cumulus_512x512.png")
            ecrire_provenance(d, ["ui_icone_vent.svg", "tex_nuage_cumulus_512x512.png"])
            r = v.valider(d)
            self.assertEqual(r.erreurs, [])
            avant = dict(v.DESTINATIONS)
            v.DESTINATIONS.update({"ui_": dest / "ui", "tex_": dest / "tex"})
            try:
                v.integrer(d, r)
            finally:
                v.DESTINATIONS.update(avant)
            self.assertTrue((dest / "ui" / "ui_icone_vent.svg").exists())
            self.assertFalse((dest / "ui" / "tex_nuage_cumulus_512x512.png").exists())
            self.assertTrue((dest / "tex" / "tex_nuage_cumulus_512x512.png").exists())
            self.assertIn("tex_nuage_cumulus_512x512.png", (dest / "tex" / "PROVENANCE.csv").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
