//! Voitures garées : une silhouette de compacte faite par le code (moins de deux cents triangles), une par teinte. Toutes les
//! voitures d'une teinte partagent leur maillage. Formes et teintes d'habillage, NON VÉRIFIÉES.

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

/// Teintes (linéaires) : surtout des gris, du blanc et du noir, quelques couleurs.
pub const TEINTES: [[f32; 4]; 6] = [
    [0.62, 0.63, 0.64, 1.0],
    [0.25, 0.26, 0.28, 1.0],
    [0.02, 0.02, 0.025, 1.0],
    [0.04, 0.09, 0.22, 1.0],
    [0.30, 0.02, 0.02, 1.0],
    [0.80, 0.80, 0.78, 1.0],
];
const VERRE: [f32; 4] = [0.015, 0.025, 0.035, 1.0];
const PNEU: [f32; 4] = [0.008, 0.008, 0.009, 1.0];

#[derive(Default)]
struct Faces {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Faces {
    /// Polygone convexe, dans le sens direct vu de l'extérieur.
    fn face(&mut self, p: &[Vec3], couleur: [f32; 4]) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let k = self.pos.len() as u32;
        for &v in p {
            self.pos.push(v.to_array());
            self.nor.push(n.to_array());
            self.col.push(couleur);
        }
        for i in 1..p.len() as u32 - 1 {
            self.idx.extend([k, k + i, k + i + 1]);
        }
    }

    /// Volume entre deux rectangles horizontaux : `(arrière, avant, demi-largeur, hauteur)` en bas puis en haut.
    fn caisse(
        &mut self,
        bas: (f32, f32, f32, f32),
        haut: (f32, f32, f32, f32),
        flancs: [f32; 4],
        dessus: [f32; 4],
    ) {
        let coins = |(x0, x1, l, y): (f32, f32, f32, f32)| {
            [
                Vec3::new(x0, y, l),
                Vec3::new(x1, y, l),
                Vec3::new(x1, y, -l),
                Vec3::new(x0, y, -l),
            ]
        };
        let (b, h) = (coins(bas), coins(haut));
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.face(&[b[i], b[j], h[j], h[i]], flancs);
        }
        self.face(&h, dessus);
    }

    /// Roue : un cylindre à huit pans couché en travers, fermé vers l'extérieur.
    fn roue(&mut self, centre: Vec3, rayon: f32, demi: f32) {
        let tour = |i: usize| {
            let (s, c) = (i as f32 / 8.0 * std::f32::consts::TAU).sin_cos();
            centre + Vec3::new(c * rayon, s * rayon, 0.0)
        };
        let (dedans, dehors) = (Vec3::Z * -demi, Vec3::Z * demi);
        for i in 0..8 {
            let (a, b) = (tour(i), tour(i + 1));
            self.face(&[a + dedans, b + dedans, b + dehors, a + dehors], PNEU);
        }
        let flanc: Vec<Vec3> = (0..8).map(|i| tour(i) + dehors).collect();
        self.face(&flanc, PNEU);
        let flanc: Vec<Vec3> = (0..8).rev().map(|i| tour(i) + dedans).collect();
        self.face(&flanc, PNEU);
    }
}

/// Le maillage d'une voiture de la teinte `k` : longueur sur X (avant vers +X), posée sur `y = 0`.
pub fn maillage(k: usize) -> Mesh {
    let teinte = TEINTES[k % TEINTES.len()];
    let mut f = Faces::default();
    // Une compacte à hayon : bas de caisse rentrant, ceinture de caisse, capot plongeant, habitacle vitré reculé sous son
    // toit.
    f.caisse(
        (-2.0, 2.0, 0.84, 0.30),
        (-2.08, 2.1, 0.90, 0.60),
        teinte,
        teinte,
    );
    f.caisse(
        (-2.08, 2.1, 0.90, 0.60),
        (-2.05, 1.72, 0.86, 0.93),
        teinte,
        teinte,
    );
    f.caisse(
        (-2.03, 0.98, 0.84, 0.93),
        (-1.72, 0.22, 0.68, 1.45),
        VERRE,
        teinte,
    );
    // Feux : blancs à l'avant, rouges à l'arrière.
    for (x, sens, couleur) in [(2.105, 1.0, TEINTES[0]), (-2.085, -1.0, TEINTES[4])] {
        for z in [-0.62, 0.62] {
            let coin = |dy: f32, dz: f32| Vec3::new(x, 0.62 + dy, z + dz * sens);
            f.face(
                &[
                    coin(-0.07, 0.17),
                    coin(-0.07, -0.17),
                    coin(0.07, -0.17),
                    coin(0.07, 0.17),
                ],
                couleur,
            );
        }
    }
    for x in [-1.35, 1.35] {
        for z in [-0.80, 0.80] {
            f.roue(Vec3::new(x, 0.31, z), 0.31, 0.11);
        }
    }
    let n = f.pos.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, f.pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, f.nor)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; n])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, f.col)
    .with_inserted_indices(Indices::U32(f.idx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn une_voiture_a_la_taille_d_une_compacte_et_ses_faces_dehors() {
        let mut m = Faces::default();
        m.caisse((-1.0, 1.0, 1.0, 0.0), (-1.0, 1.0, 1.0, 2.0), PNEU, PNEU);
        for (p, n) in m.pos.iter().zip(&m.nor) {
            assert!(
                (Vec3::from(*p) - Vec3::Y).dot(Vec3::from(*n)) > 0.0,
                "{p:?} {n:?}"
            );
        }
        let mut roue = Faces::default();
        roue.roue(Vec3::ZERO, 1.0, 0.5);
        for (p, n) in roue.pos.iter().zip(&roue.nor) {
            assert!(Vec3::from(*p).dot(Vec3::from(*n)) > 0.0, "{p:?} {n:?}");
        }
        let auto = maillage(0);
        let Some(VertexAttributeValues::Float32x3(normales)) =
            auto.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("normales");
        };
        let Some(VertexAttributeValues::Float32x3(pos)) = auto.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        for (p, n) in pos.iter().zip(normales) {
            if p[0].abs() > 2.08 && (0.5..0.75).contains(&p[1]) && n[0].abs() > 0.9 {
                assert!(p[0] * n[0] > 0.0, "{p:?} {n:?}");
            }
        }
        let etendue = |i: usize| {
            pos.iter().map(|p| p[i]).fold(f32::MIN, f32::max)
                - pos.iter().map(|p| p[i]).fold(f32::MAX, f32::min)
        };
        assert!((4.0..4.4).contains(&etendue(0)));
        assert!(auto.indices().is_some_and(|i| i.len() < 600));
        assert!((1.35..1.55).contains(&etendue(1)) && (1.7..1.9).contains(&etendue(2)));
    }
}
