//! Niveaux de détail des appareils vus de loin : des copies simplifiées (meshoptimizer) dont l'écart à l'original est
//! borné, montrées seulement assez loin pour que cet écart reste sous le pixel. De près, c'est le maillage d'origine.

use bevy::camera::visibility::VisibilityRange;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use meshopt::{SimplifyOptions, VertexDataAdapter};

/// Paliers : distance à partir de laquelle on les montre (m) et écart toléré à l'original (m). À 1080 lignes et 60° de
/// champ, un pixel couvre environ un millimètre par mètre : chaque écart reste sous le demi-pixel, envergure comprise.
const PALIERS: [(f32, f32); 2] = [(20.0, 0.005), (130.0, 0.05)];
/// En dessous, simplifier ne rapporte rien.
const TRIANGLES_MINI: usize = 1500;

/// Un maillage et la plage de distances où le montrer (`None` : toujours).
pub type Niveau = (Mesh, Option<VisibilityRange>);

/// Le maillage d'origine, suivi de ses copies allégées quand elles en valent la peine.
pub fn niveaux(mesh: Mesh) -> Vec<Niveau> {
    let mut reste = mesh.indices().map_or(0, Indices::len) / 3;
    let mut copies: Vec<(f32, Mesh)> = Vec::new();
    if reste >= TRIANGLES_MINI {
        for (depuis, ecart) in PALIERS {
            // Chaque copie part de l'original : les écarts ne s'additionnent pas.
            let Some(m) = simplifier(&mesh, ecart) else {
                continue;
            };
            let n = m.indices().map_or(0, Indices::len) / 3;
            if n * 10 <= reste * 7 {
                reste = n;
                copies.push((depuis, m));
            }
        }
    }
    if copies.is_empty() {
        return vec![(mesh, None)];
    }
    let debuts: Vec<f32> = std::iter::once(0.0)
        .chain(copies.iter().map(|c| c.0))
        .chain(std::iter::once(1.0e7))
        .collect();
    std::iter::once(mesh)
        .chain(copies.into_iter().map(|c| c.1))
        .zip(debuts.windows(2))
        .map(|(m, f)| (m, Some(VisibilityRange::abrupt(f[0], f[1]))))
        .collect()
}

/// Copie à au plus `ecart` mètres de l'original, avec ses seuls sommets utilisés. `None` si le maillage n'est pas fait de
/// triangles indexés à attributs en flottants.
fn simplifier(mesh: &Mesh, ecart: f32) -> Option<Mesh> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let indices: Vec<u32> = mesh.indices()?.iter().map(|i| i as u32).collect();
    let sommets =
        VertexDataAdapter::new(meshopt::typed_to_bytes(positions), size_of::<[f32; 3]>(), 0)
            .ok()?;
    let allege = meshopt::simplify(
        &indices,
        &sommets,
        0,
        ecart,
        SimplifyOptions::ErrorAbsolute,
        None,
    );
    if allege.is_empty() {
        return None;
    }
    // Nouveaux numéros des sommets gardés, dans l'ordre de leur premier emploi.
    let mut rang = vec![u32::MAX; positions.len()];
    let mut gardes: Vec<usize> = Vec::new();
    let nouveaux: Vec<u32> = allege
        .iter()
        .map(|&i| {
            let r = &mut rang[i as usize];
            if *r == u32::MAX {
                *r = gardes.len() as u32;
                gardes.push(i as usize);
            }
            *r
        })
        .collect();
    let mut copie = Mesh::new(PrimitiveTopology::TriangleList, mesh.asset_usage);
    for (attribut, valeurs) in mesh.attributes() {
        use VertexAttributeValues as V;
        let valeurs = match valeurs {
            V::Float32x2(v) => V::Float32x2(gardes.iter().map(|&i| v[i]).collect()),
            V::Float32x3(v) => V::Float32x3(gardes.iter().map(|&i| v[i]).collect()),
            V::Float32x4(v) => V::Float32x4(gardes.iter().map(|&i| v[i]).collect()),
            _ => return None,
        };
        copie.insert_attribute(*attribut, valeurs);
    }
    copie.insert_indices(Indices::U32(nouveaux));
    Some(copie)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangles(m: &Mesh) -> usize {
        m.indices().map_or(0, Indices::len) / 3
    }

    #[test]
    fn une_sphere_fine_s_allege_sans_s_ecarter() {
        let sphere = Sphere::new(1.0).mesh().uv(128, 96);
        let n = niveaux(sphere.clone());
        assert!(n.len() >= 2, "{}", n.len());
        assert_eq!(triangles(&n[0].0), triangles(&sphere));
        for (m, plage) in &n[1..] {
            assert!(triangles(m) < triangles(&sphere) / 2, "{}", triangles(m));
            assert!(plage.is_some());
            let Some(VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions")
            };
            // Les sommets gardés sont ceux de la sphère d'origine.
            assert!(
                p.iter()
                    .all(|p| (Vec3::from(*p).length() - 1.0).abs() < 1e-4)
            );
        }
        // Les plages se suivent sans trou ni recouvrement, de 0 à très loin.
        let plages: Vec<_> = n.iter().filter_map(|x| x.1.clone()).collect();
        assert_eq!(plages[0].start_margin.start, 0.0);
        for f in plages.windows(2) {
            assert_eq!(f[0].end_margin.end, f[1].start_margin.start);
        }
    }

    #[test]
    fn un_petit_maillage_reste_tel_quel() {
        let n = niveaux(Cuboid::new(1.0, 1.0, 1.0).mesh().build());
        assert_eq!(n.len(), 1);
        assert!(n[0].1.is_none());
    }
}
