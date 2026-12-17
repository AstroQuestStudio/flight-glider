//! Icônes linéaires fines, dessinées par le code (aucun fichier à livrer) : chaque icône est une liste de traits sur une
//! grille de 24 unités, tracée avec un bord lissé dans une image blanche transparente, teintée à l'affichage.

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Côté (pixels) de la texture d'une icône : 4 fois la grille, pour rester nette jusqu'à 48 px d'affichage.
const COTE: u32 = 96;
const GRILLE: f32 = 24.0;
/// Épaisseur du trait sur la grille (fine).
const TRAIT: f32 = 1.55;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icone {
    Accueil,
    Planeur,
    Carte,
    Globe,
    Reglages,
    Retour,
    Gauche,
    Droite,
    Bas,
    Recherche,
    Etoile,
    Cadenas,
    Horloge,
    Pin,
    Nuage,
    Ecran,
    Manette,
    Audio,
    Boussole,
    Fenetre,
    Accessibilite,
    Joueurs,
    Academie,
    Fermer,
    Plus,
    Moins,
    Coche,
    Soleil,
    Montagne,
    Envergure,
    Masse,
    Palette,
    Visee,
}

impl Icone {
    pub const TOUTES: [Icone; 33] = [
        Icone::Accueil,
        Icone::Planeur,
        Icone::Carte,
        Icone::Globe,
        Icone::Reglages,
        Icone::Retour,
        Icone::Gauche,
        Icone::Droite,
        Icone::Bas,
        Icone::Recherche,
        Icone::Etoile,
        Icone::Cadenas,
        Icone::Horloge,
        Icone::Pin,
        Icone::Nuage,
        Icone::Ecran,
        Icone::Manette,
        Icone::Audio,
        Icone::Boussole,
        Icone::Fenetre,
        Icone::Accessibilite,
        Icone::Joueurs,
        Icone::Academie,
        Icone::Fermer,
        Icone::Plus,
        Icone::Moins,
        Icone::Coche,
        Icone::Soleil,
        Icone::Montagne,
        Icone::Envergure,
        Icone::Masse,
        Icone::Palette,
        Icone::Visee,
    ];
}

/// Un trait de l'icône, sur la grille de 24.
enum T {
    /// Ligne brisée ouverte.
    L(&'static [(f32, f32)]),
    /// Polygone fermé.
    P(&'static [(f32, f32)]),
    /// Cercle (centre, rayon).
    C(f32, f32, f32),
    /// Ellipse (centre, rayons).
    E(f32, f32, f32, f32),
    /// Arc (centre, rayon, angle de départ et d'arrivée en degrés, 0 = à droite, 90 = en bas).
    A(f32, f32, f32, f32, f32),
}

fn traits(i: Icone) -> Vec<T> {
    use Icone::*;
    match i {
        Accueil => vec![
            T::L(&[(3.0, 11.0), (12.0, 3.5), (21.0, 11.0)]),
            T::L(&[(5.5, 9.5), (5.5, 20.5), (18.5, 20.5), (18.5, 9.5)]),
            T::L(&[(10.0, 20.5), (10.0, 14.5), (14.0, 14.5), (14.0, 20.5)]),
        ],
        Planeur => vec![
            T::L(&[(12.0, 4.5), (12.0, 19.5)]),
            T::L(&[
                (1.5, 12.5),
                (7.0, 10.8),
                (12.0, 10.2),
                (17.0, 10.8),
                (22.5, 12.5),
            ]),
            T::L(&[(8.8, 19.2), (12.0, 18.0), (15.2, 19.2)]),
        ],
        Carte => vec![
            T::A(12.0, 10.0, 7.0, 180.0, 360.0),
            T::L(&[(5.0, 10.0), (12.0, 21.5), (19.0, 10.0)]),
            T::C(12.0, 10.0, 2.6),
        ],
        Globe => vec![
            T::C(12.0, 12.0, 9.5),
            T::L(&[(2.5, 12.0), (21.5, 12.0)]),
            T::E(12.0, 12.0, 4.2, 9.5),
            T::A(12.0, 2.0, 11.0, 50.0, 130.0),
            T::A(12.0, 22.0, 11.0, 230.0, 310.0),
        ],
        Reglages => vec![
            T::C(12.0, 12.0, 3.0),
            T::C(12.0, 12.0, 7.2),
            T::L(&[(12.0, 2.2), (12.0, 4.8)]),
            T::L(&[(12.0, 19.2), (12.0, 21.8)]),
            T::L(&[(2.2, 12.0), (4.8, 12.0)]),
            T::L(&[(19.2, 12.0), (21.8, 12.0)]),
            T::L(&[(5.1, 5.1), (6.9, 6.9)]),
            T::L(&[(17.1, 17.1), (18.9, 18.9)]),
            T::L(&[(18.9, 5.1), (17.1, 6.9)]),
            T::L(&[(6.9, 17.1), (5.1, 18.9)]),
        ],
        Retour => vec![
            T::L(&[(20.0, 12.0), (4.5, 12.0)]),
            T::L(&[(10.5, 5.5), (4.0, 12.0), (10.5, 18.5)]),
        ],
        Gauche => vec![T::L(&[(15.0, 5.0), (8.0, 12.0), (15.0, 19.0)])],
        Droite => vec![T::L(&[(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)])],
        Bas => vec![T::L(&[(5.0, 9.0), (12.0, 16.0), (19.0, 9.0)])],
        Recherche => vec![T::C(10.5, 10.5, 6.5), T::L(&[(15.4, 15.4), (21.0, 21.0)])],
        Etoile => vec![T::P(&[
            (12.0, 3.0),
            (14.6, 9.0),
            (21.0, 9.5),
            (16.1, 13.8),
            (17.6, 20.2),
            (12.0, 16.8),
            (6.4, 20.2),
            (7.9, 13.8),
            (3.0, 9.5),
            (9.4, 9.0),
        ])],
        Cadenas => vec![
            T::P(&[(5.0, 11.0), (19.0, 11.0), (19.0, 21.0), (5.0, 21.0)]),
            T::A(12.0, 8.0, 4.5, 180.0, 360.0),
            T::L(&[(7.5, 8.0), (7.5, 11.0)]),
            T::L(&[(16.5, 8.0), (16.5, 11.0)]),
        ],
        Horloge => vec![
            T::C(12.0, 12.0, 9.5),
            T::L(&[(12.0, 6.5), (12.0, 12.0), (16.0, 14.2)]),
        ],
        Pin => vec![
            T::C(12.0, 12.0, 3.0),
            T::L(&[(12.0, 2.5), (12.0, 6.0)]),
            T::L(&[(12.0, 18.0), (12.0, 21.5)]),
            T::L(&[(2.5, 12.0), (6.0, 12.0)]),
            T::L(&[(18.0, 12.0), (21.5, 12.0)]),
        ],
        Nuage => vec![
            T::A(7.0, 15.0, 4.0, 90.0, 270.0),
            T::A(12.0, 11.0, 5.0, 190.0, 345.0),
            T::A(17.5, 14.5, 4.5, 270.0, 450.0),
            T::L(&[(7.0, 19.0), (17.5, 19.0)]),
        ],
        Ecran => vec![
            T::P(&[(3.0, 4.5), (21.0, 4.5), (21.0, 16.5), (3.0, 16.5)]),
            T::L(&[(12.0, 16.5), (12.0, 20.0)]),
            T::L(&[(8.0, 20.0), (16.0, 20.0)]),
        ],
        Manette => vec![
            T::P(&[
                (6.5, 7.5),
                (17.5, 7.5),
                (21.8, 16.5),
                (19.5, 18.5),
                (16.0, 15.0),
                (8.0, 15.0),
                (4.5, 18.5),
                (2.2, 16.5),
            ]),
            T::L(&[(7.5, 9.8), (7.5, 13.0)]),
            T::L(&[(5.9, 11.4), (9.1, 11.4)]),
            T::C(16.0, 10.4, 0.9),
            T::C(18.2, 12.6, 0.9),
        ],
        Audio => vec![
            T::P(&[
                (3.0, 9.0),
                (7.0, 9.0),
                (12.0, 5.0),
                (12.0, 19.0),
                (7.0, 15.0),
                (3.0, 15.0),
            ]),
            T::A(12.0, 12.0, 4.5, -48.0, 48.0),
            T::A(12.0, 12.0, 8.5, -48.0, 48.0),
        ],
        Boussole => vec![
            T::C(12.0, 12.0, 9.5),
            T::P(&[(15.8, 8.2), (13.6, 13.6), (8.2, 15.8), (10.4, 10.4)]),
        ],
        Fenetre => vec![
            T::P(&[(3.0, 5.0), (21.0, 5.0), (21.0, 19.0), (3.0, 19.0)]),
            T::L(&[(3.0, 9.5), (21.0, 9.5)]),
        ],
        Accessibilite => vec![
            T::C(12.0, 5.0, 2.0),
            T::L(&[(4.5, 9.0), (12.0, 10.5), (19.5, 9.0)]),
            T::L(&[(12.0, 10.5), (12.0, 15.0)]),
            T::L(&[(8.0, 21.5), (12.0, 15.0), (16.0, 21.5)]),
        ],
        Joueurs => vec![
            T::C(9.0, 8.0, 3.5),
            T::A(9.0, 20.0, 6.5, 180.0, 360.0),
            T::C(17.5, 9.0, 2.6),
            T::A(17.5, 20.0, 4.0, 220.0, 360.0),
        ],
        Academie => vec![
            T::P(&[(12.0, 4.5), (22.0, 9.5), (12.0, 14.5), (2.0, 9.5)]),
            T::L(&[
                (6.0, 12.0),
                (6.0, 16.0),
                (12.0, 19.0),
                (18.0, 16.0),
                (18.0, 12.0),
            ]),
            T::L(&[(22.0, 9.5), (22.0, 15.0)]),
        ],
        Fermer => vec![
            T::L(&[(5.5, 5.5), (18.5, 18.5)]),
            T::L(&[(18.5, 5.5), (5.5, 18.5)]),
        ],
        Plus => vec![
            T::L(&[(12.0, 5.0), (12.0, 19.0)]),
            T::L(&[(5.0, 12.0), (19.0, 12.0)]),
        ],
        Moins => vec![T::L(&[(5.0, 12.0), (19.0, 12.0)])],
        Coche => vec![T::L(&[(4.5, 12.5), (9.5, 17.5), (19.5, 6.5)])],
        Soleil => vec![
            T::C(12.0, 12.0, 4.2),
            T::L(&[(12.0, 2.5), (12.0, 5.0)]),
            T::L(&[(12.0, 19.0), (12.0, 21.5)]),
            T::L(&[(2.5, 12.0), (5.0, 12.0)]),
            T::L(&[(19.0, 12.0), (21.5, 12.0)]),
            T::L(&[(5.3, 5.3), (7.0, 7.0)]),
            T::L(&[(17.0, 17.0), (18.7, 18.7)]),
            T::L(&[(18.7, 5.3), (17.0, 7.0)]),
            T::L(&[(7.0, 17.0), (5.3, 18.7)]),
        ],
        Montagne => vec![T::L(&[
            (2.5, 19.5),
            (9.0, 7.5),
            (13.5, 14.5),
            (16.5, 10.5),
            (21.5, 19.5),
            (2.5, 19.5),
        ])],
        Envergure => vec![
            T::L(&[(2.5, 12.0), (21.5, 12.0)]),
            T::L(&[(2.5, 8.0), (2.5, 16.0)]),
            T::L(&[(21.5, 8.0), (21.5, 16.0)]),
            T::L(&[(6.0, 9.5), (2.5, 12.0), (6.0, 14.5)]),
            T::L(&[(18.0, 9.5), (21.5, 12.0), (18.0, 14.5)]),
        ],
        Masse => vec![
            T::P(&[(7.0, 8.5), (17.0, 8.5), (20.5, 20.0), (3.5, 20.0)]),
            T::C(12.0, 5.2, 2.2),
        ],
        Palette => vec![
            T::C(12.0, 12.0, 9.5),
            T::C(8.0, 11.0, 1.1),
            T::C(11.5, 7.5, 1.1),
            T::C(16.0, 9.5, 1.1),
            T::C(16.5, 14.5, 1.1),
        ],
        Visee => vec![
            T::C(12.0, 12.0, 7.5),
            T::L(&[(12.0, 2.5), (12.0, 7.0)]),
            T::L(&[(12.0, 17.0), (12.0, 21.5)]),
            T::L(&[(2.5, 12.0), (7.0, 12.0)]),
            T::L(&[(17.0, 12.0), (21.5, 12.0)]),
        ],
    }
}

/// Distance d'un point à un segment.
fn dist_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let (apx, apy) = (p.0 - a.0, p.1 - a.1);
    let l2 = abx * abx + aby * aby;
    let t = if l2 > 1e-9 {
        ((apx * abx + apy * aby) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (dx, dy) = (apx - t * abx, apy - t * aby);
    (dx * dx + dy * dy).sqrt()
}

/// Les segments de tous les traits d'une icône (arcs, cercles et ellipses découpés en petits segments).
fn segments(i: Icone) -> Vec<((f32, f32), (f32, f32))> {
    let mut out = Vec::new();
    let mut poly = |pts: &[(f32, f32)], ferme: bool| {
        for w in pts.windows(2) {
            out.push((w[0], w[1]));
        }
        if ferme && pts.len() > 2 {
            out.push((pts[pts.len() - 1], pts[0]));
        }
    };
    for t in traits(i) {
        match t {
            T::L(p) => poly(p, false),
            T::P(p) => poly(p, true),
            T::C(cx, cy, r) => poly(&arc(cx, cy, r, r, 0.0, 360.0), false),
            T::E(cx, cy, rx, ry) => poly(&arc(cx, cy, rx, ry, 0.0, 360.0), false),
            T::A(cx, cy, r, a0, a1) => poly(&arc(cx, cy, r, r, a0, a1), false),
        }
    }
    out
}

fn arc(cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32) -> Vec<(f32, f32)> {
    let n = (((a1 - a0).abs() / 10.0).ceil() as usize).max(2);
    (0..=n)
        .map(|k| {
            let a = (a0 + (a1 - a0) * k as f32 / n as f32).to_radians();
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

/// Tableau de pixels RGBA (blanc, transparence = couverture du trait) d'une icône.
pub fn rasterise(i: Icone) -> Vec<u8> {
    let segs = segments(i);
    let k = GRILLE / COTE as f32;
    let demi = TRAIT * 0.5;
    let mut px = vec![255u8; (COTE * COTE * 4) as usize];
    for y in 0..COTE {
        for x in 0..COTE {
            let p = ((x as f32 + 0.5) * k, (y as f32 + 0.5) * k);
            let d = segs
                .iter()
                .map(|&(a, b)| dist_segment(p, a, b))
                .fold(f32::MAX, f32::min);
            // Bord lissé sur un pixel de texture.
            let c = ((demi - d) / k + 0.5).clamp(0.0, 1.0);
            px[((y * COTE + x) * 4 + 3) as usize] = (c * 255.0).round() as u8;
        }
    }
    px
}

/// Images des icônes, prêtes à servir (`ImageNode`).
#[derive(Resource, Default)]
pub struct Icones(HashMap<Icone, Handle<Image>>);

impl Icones {
    pub fn get(&self, i: Icone) -> Handle<Image> {
        self.0.get(&i).cloned().unwrap_or_default()
    }
}

pub fn creer(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut m = HashMap::new();
    for i in Icone::TOUTES {
        let mut img = Image::new(
            Extent3d {
                width: COTE,
                height: COTE,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rasterise(i),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
        m.insert(i, images.add(img));
    }
    commands.insert_resource(Icones(m));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_icone_a_un_trait_visible_et_un_fond_transparent() {
        for i in Icone::TOUTES {
            let px = rasterise(i);
            assert_eq!(px.len(), (COTE * COTE * 4) as usize);
            let opaques = px.chunks(4).filter(|p| p[3] > 128).count();
            let vides = px.chunks(4).filter(|p| p[3] == 0).count();
            assert!(opaques > 150, "{i:?} : trait invisible ({opaques})");
            assert!(vides > (COTE * COTE) as usize / 2, "{i:?} : trop plein");
        }
    }

    #[test]
    fn le_planeur_est_symetrique_a_gauche_et_a_droite() {
        let px = rasterise(Icone::Planeur);
        let somme = |x0: u32, x1: u32| {
            (0..COTE)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .map(|(x, y)| px[((y * COTE + x) * 4 + 3) as usize] as u32)
                .sum::<u32>()
        };
        let (g, d) = (somme(0, COTE / 2), somme(COTE / 2, COTE));
        assert!((g as f32 - d as f32).abs() / (g as f32) < 0.05);
    }
}
