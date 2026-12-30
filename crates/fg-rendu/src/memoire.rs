//! Mémoire : allège les maillages avant leur envoi à la carte graphique, et tient l'inventaire qui dit où elle part. Avec
//! `FG_MEMOIRE=1`, écrit toutes les vingt images les allocations vivantes de la carte graphique, puis les copies que le
//! processeur garde (images et maillages).

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{AttributeQuantization, MeshVertexAttribute, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::mesh::{RenderMesh, RenderMeshBufferInfo};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{IndexFormat, Texture, TextureFormat};
use bevy::render::renderer::RenderDevice;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};

/// Mémoire résidente du jeu (Mio), lue dans `/proc` ; 0 hors de Linux.
pub fn residente_mo() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("VmRSS:"))
                .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
        })
        .map_or(0, |ko| ko / 1024)
}

fn mio(octets: u64) -> f64 {
    octets as f64 / 1_048_576.0
}

/// Regroupe des allocations par (nom, taille) et rend les `n` groupes les plus lourds.
fn plus_lourds(
    tout: impl Iterator<Item = (String, u64)>,
    n: usize,
) -> Vec<(String, u64, usize, u64)> {
    let mut groupes: HashMap<(String, u64), usize> = HashMap::new();
    for cle in tout {
        *groupes.entry(cle).or_default() += 1;
    }
    let mut v: Vec<_> = groupes
        .into_iter()
        .map(|((nom, taille), nombre)| (nom, taille, nombre, taille * nombre as u64))
        .collect();
    v.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.0.cmp(&b.0)));
    v.truncate(n);
    v
}

/// Octets d'une texture, tous niveaux et toutes couches.
fn octets_texture(t: &Texture) -> u64 {
    let f: TextureFormat = t.format();
    let (bl, bh) = f.block_dimensions();
    let bloc = u64::from(f.block_copy_size(None).unwrap_or(4));
    (0..t.mip_level_count())
        .map(|m| {
            let l = u64::from((t.width() >> m).max(1).div_ceil(bl));
            let h = u64::from((t.height() >> m).max(1).div_ceil(bh));
            l * h * bloc * u64::from(t.depth_or_array_layers())
        })
        .sum()
}

/// Ce que les images et les maillages prennent sur la carte, avec de quoi les reconnaître (taille et format).
fn contenu(images: &RenderAssets<GpuImage>, meshes: &RenderAssets<RenderMesh>) {
    let textures = images.iter().map(|(_, im)| {
        let t = &im.texture;
        let nom = format!(
            "{}x{}x{} {:?} mips {}",
            t.width(),
            t.height(),
            t.depth_or_array_layers(),
            t.format(),
            t.mip_level_count()
        );
        (nom, octets_texture(t))
    });
    for (nom, taille, nombre, total) in plus_lourds(textures, 20) {
        eprintln!(
            "  texture {:>7.1} Mio = {nombre:>4} x {:>6.1}  {nom}",
            mio(total),
            mio(taille)
        );
    }
    // Les maillages se reconnaissent à la taille d'un sommet.
    let mut par_sommet: HashMap<u64, (usize, u64, u64)> = HashMap::new();
    for (_, m) in meshes.iter() {
        let pas = m.layout.0.layout().array_stride;
        let indices = match m.buffer_info {
            RenderMeshBufferInfo::Indexed {
                count,
                index_format,
            } => {
                u64::from(count)
                    * match index_format {
                        IndexFormat::Uint16 => 2,
                        IndexFormat::Uint32 => 4,
                    }
            }
            RenderMeshBufferInfo::NonIndexed => 0,
        };
        let c = par_sommet.entry(pas).or_default();
        c.0 += 1;
        c.1 += u64::from(m.vertex_count) * pas;
        c.2 += indices;
    }
    let mut v: Vec<_> = par_sommet.into_iter().collect();
    v.sort_by_key(|(_, c)| std::cmp::Reverse(c.1 + c.2));
    for (pas, (nombre, sommets, indices)) in v {
        eprintln!(
            "  maillages à {pas:>3} octets par sommet : {nombre:>5}, sommets {:>6.1} Mio, indices {:>6.1} Mio",
            mio(sommets),
            mio(indices)
        );
    }
}

fn carte(
    device: Res<RenderDevice>,
    textures: Res<RenderAssets<GpuImage>>,
    meshes: Res<RenderAssets<RenderMesh>>,
    mut images: Local<u32>,
) {
    *images += 1;
    if *images % 20 != 1 {
        return;
    }
    let Some(r) = device.wgpu_device().generate_allocator_report() else {
        eprintln!("mémoire graphique : pas d'inventaire avec cette interface");
        return;
    };
    eprintln!(
        "mémoire graphique (image {}) : {:.0} Mio alloués, {:.0} Mio réservés",
        *images,
        mio(r.total_allocated_bytes),
        mio(r.total_reserved_bytes)
    );
    let lourds = plus_lourds(r.allocations.into_iter().map(|a| (a.name, a.size)), 30);
    for (nom, taille, nombre, total) in lourds {
        eprintln!(
            "  carte {:>7.1} Mio = {nombre:>4} x {:>6.1}  {nom}",
            mio(total),
            mio(taille)
        );
    }
    contenu(&textures, &meshes);
}

fn processeur(images: Res<Assets<Image>>, meshes: Res<Assets<Mesh>>, mut n: Local<u32>) {
    *n += 1;
    if *n % 20 != 1 {
        return;
    }
    let textures = || {
        images.iter().filter_map(|(_, im)| {
            let o = im.data.as_ref()?.len() as u64;
            let d = &im.texture_descriptor;
            let nom = format!(
                "{}x{}x{} {:?} mips {}",
                d.size.width,
                d.size.height,
                d.size.depth_or_array_layers,
                d.format,
                d.mip_level_count
            );
            Some((nom, o))
        })
    };
    let maillages: u64 = meshes
        .iter()
        .map(|(_, m)| {
            // Un maillage déjà remis à la carte n'a plus de données ici : il compte pour zéro.
            let sommets: u64 = m
                .try_attributes()
                .map_or(0, |a| a.map(|(_, v)| v.get_bytes().len() as u64).sum());
            let indices = m.try_indices().map_or(0, |i| {
                let taille = match i {
                    bevy::mesh::Indices::U16(_) => 2,
                    bevy::mesh::Indices::U32(_) => 4,
                };
                i.len() as u64 * taille
            });
            sommets + indices
        })
        .sum();
    eprintln!(
        "mémoire processeur (image {}) : résidente {} Mo, images gardées {:.0} Mio, maillages gardés {:.0} Mio",
        *n,
        residente_mo(),
        mio(textures().map(|t| t.1).sum()),
        mio(maillages)
    );
    for (nom, taille, nombre, total) in plus_lourds(textures(), 20) {
        eprintln!(
            "  image {:>7.1} Mio = {nombre:>4} x {:>6.1}  {nom}",
            mio(total),
            mio(taille)
        );
    }
}

/// Étendue (max − min) des coordonnées de texture, `None` si absentes ou déjà compressées.
fn etendue(mesh: &Mesh, attribut: MeshVertexAttribute) -> Option<Vec2> {
    let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(attribut) else {
        return None;
    };
    let (bas, haut) = uv.iter().fold((Vec2::MAX, Vec2::MIN), |(b, h), &v| {
        (b.min(v.into()), h.max(v.into()))
    });
    (!uv.is_empty()).then(|| haut - bas)
}

/// Allège un maillage sans rien changer à l'image ni aux shaders (Bevy décompresse dans le sien) :
/// - indices sur 16 bits quand le nombre de sommets le permet (exact) ;
/// - couleurs en demi-précision (8 octets au lieu de 16, les valeurs au-delà de 1 restent) ;
/// - normales et tangentes en octaèdre 16 bits (4 octets au lieu de 12 et 16) ;
/// - coordonnées de texture sur 16 bits (4 octets au lieu de 8) quand l'erreur est invisible : la première si son
///   étendue tient dans 2 (pas sous 1/30 000), la seconde si elle est la même à tous les sommets (la couche de photo
///   d'un morceau de terrain). Les façades, qui rangent leurs fiches en entiers dans la seconde, restent en 32 bits.
fn alleger(mesh: &mut Mesh) {
    mesh.compress_indices();
    // Attribut absent ou déjà converti : rien à faire.
    let _ = mesh.quantize_colors(AttributeQuantization::Float16);
    let _ = mesh.compress_normals();
    let _ = mesh.compress_tangents();
    if etendue(mesh, Mesh::ATTRIBUTE_UV_0).is_some_and(|e| e.max_element() <= 2.0) {
        let _ = mesh.compress_uv0();
    }
    if etendue(mesh, Mesh::ATTRIBUTE_UV_1) == Some(Vec2::ZERO) {
        let _ = mesh.compress_uv1();
    }
}

/// Allège chaque maillage neuf avant qu'il parte vers la carte graphique. Seuls ceux que le processeur ne relit pas
/// (`RENDER_WORLD` seul) sont touchés.
fn alleger_les_neufs(mut neufs: MessageReader<AssetEvent<Mesh>>, mut meshes: ResMut<Assets<Mesh>>) {
    for e in neufs.read() {
        let AssetEvent::Added { id } = e else {
            continue;
        };
        // Sans avertir d'un changement : le maillage n'est envoyé qu'une fois, déjà allégé.
        if let Some(mesh) = meshes.get_mut_untracked(*id)
            && mesh.asset_usage == RenderAssetUsages::RENDER_WORLD
            && mesh.try_attributes().is_ok()
        {
            alleger(mesh);
        }
    }
}

pub struct MemoirePlugin;

impl Plugin for MemoirePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Last, alleger_les_neufs);
        if std::env::var_os("FG_MEMOIRE").is_none() {
            return;
        }
        app.add_systems(Last, processeur);
        if let Some(rendu) = app.get_sub_app_mut(RenderApp) {
            rendu.add_systems(Render, carte.in_set(RenderSystems::Cleanup));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_maillage_allege_garde_ses_triangles_et_ses_couleurs_au_dela_de_un() {
        use bevy::mesh::{Indices, PrimitiveTopology};
        let mut m = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.25f32, 1.0, 2.5, 0.0]; 3])
        .with_inserted_indices(Indices::U32(vec![2, 0, 1]));
        alleger(&mut m);
        assert_eq!(m.indices(), Some(&Indices::U16(vec![2, 0, 1])));
        let Some(VertexAttributeValues::Float16x4(c)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else {
            panic!("couleurs en demi-précision attendues");
        };
        assert_eq!(c[0].map(f32::from), [0.25, 1.0, 2.5, 0.0]);
        // Une seconde passe ne change rien.
        alleger(&mut m);
        assert_eq!(m.count_vertices(), 3);
    }

    #[test]
    fn les_coordonnees_ne_sont_compressees_que_si_c_est_invisible() {
        use bevy::mesh::PrimitiveTopology;
        let maillage = |uv0: Vec<[f32; 2]>, uv1: Vec<[f32; 2]>| {
            let mut m = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv0)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv1);
            alleger(&mut m);
            let octets = |a: MeshVertexAttribute| m.attribute(a).map(|v| v.get_bytes().len() / 3);
            (
                octets(Mesh::ATTRIBUTE_NORMAL),
                octets(Mesh::ATTRIBUTE_UV_0),
                octets(Mesh::ATTRIBUTE_UV_1),
            )
        };
        // Morceau de terrain : photo dans [0, 1], couche constante.
        let uv = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        assert_eq!(
            maillage(uv, vec![[7.0, 0.0]; 3]),
            (Some(4), Some(4), Some(4))
        );
        // Façade : travées au-delà de 2 et fiche qui varie.
        let travees = vec![[0.0, 0.0], [14.0, 0.0], [0.0, 3.0]];
        let fiches = vec![[14.0, 40_000.0], [14.0, 40_000.0], [3.0, 40_000.0]];
        assert_eq!(maillage(travees, fiches), (Some(4), Some(8), Some(8)));
    }

    #[test]
    fn les_allocations_se_regroupent_par_nom_et_taille() {
        let tout = [("a", 10), ("b", 25), ("a", 10), ("a", 10), ("a", 4)];
        let v = plus_lourds(tout.iter().map(|(n, t)| (n.to_string(), *t)), 2);
        assert_eq!(v, [("a".into(), 10, 3, 30), ("b".into(), 25, 1, 25)]);
    }
}
