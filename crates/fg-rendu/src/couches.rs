//! Envoi d'une seule couche (et de ses mipmaps) dans un tableau de textures déjà sur la carte graphique.
//!
//! Bevy ne sait que recréer l'image entière : une tuile photo de 700 Ko renvoyait tout le tableau (11 Mo), et il fallait
//! en garder une copie en mémoire centrale. Ici la texture reste en place et `write_texture` n'écrit que la couche neuve.

use bevy::prelude::*;
use bevy::render::{
    ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems,
    render_asset::RenderAssets,
    render_resource::{
        Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect,
    },
    renderer::RenderQueue,
    texture::GpuImage,
};

/// Une couche BC1 à écrire : chaîne de mipmaps complète, du côté `side` jusqu'à un texel.
pub struct Envoi {
    pub image: AssetId<Image>,
    pub side: usize,
    pub layer: u32,
    pub data: Vec<u8>,
    essais: u16,
}

impl Envoi {
    pub fn new(image: AssetId<Image>, side: usize, layer: usize, data: Vec<u8>) -> Self {
        Self {
            image,
            side,
            layer: layer as u32,
            data,
            essais: 0,
        }
    }
}

/// Images d'attente avant d'abandonner un envoi dont la texture n'arrive jamais (tableau détruit entre-temps).
const ESSAIS_MAX: u16 = 600;

/// Un niveau de mipmap d'une couche BC1 : place dans les données et taille en blocs de 4 × 4.
#[derive(Debug, PartialEq, Eq)]
pub struct Niveau {
    pub mip: u32,
    pub debut: usize,
    pub octets: usize,
    pub blocs: u32,
}

pub fn niveaux(side: usize) -> Vec<Niveau> {
    let (mut s, mut mip, mut debut) = (side.max(1), 0, 0);
    let mut v = Vec::new();
    loop {
        let blocs = s.div_ceil(4);
        let octets = blocs * blocs * 8;
        v.push(Niveau {
            mip,
            debut,
            octets,
            blocs: blocs as u32,
        });
        if s == 1 {
            return v;
        }
        debut += octets;
        s /= 2;
        mip += 1;
    }
}

#[derive(Resource, Default)]
struct EnAttente(Vec<Envoi>);

fn extraire(mut main: ResMut<MainWorld>, mut attente: ResMut<EnAttente>) {
    let Some(mut terrain) = main.get_resource_mut::<crate::terrain::Terrain>() else {
        return;
    };
    // Lecture seule d'abord : ne pas marquer la ressource modifiée à chaque image.
    if terrain.envois().is_empty() {
        return;
    }
    attente.0.append(terrain.envois_mut());
}

fn envoyer(
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
    mut attente: ResMut<EnAttente>,
) {
    attente.0.retain_mut(|e| {
        let Some(gpu) = images.get(e.image) else {
            e.essais += 1;
            return e.essais < ESSAIS_MAX;
        };
        for n in niveaux(e.side) {
            let Some(data) = e.data.get(n.debut..n.debut + n.octets) else {
                break;
            };
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &gpu.texture,
                    mip_level: n.mip,
                    origin: Origin3d {
                        x: 0,
                        y: 0,
                        z: e.layer,
                    },
                    aspect: TextureAspect::All,
                },
                data,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(n.blocs * 8),
                    rows_per_image: Some(n.blocs),
                },
                // Sous 4 px, une texture compressée se copie par bloc entier.
                Extent3d {
                    width: n.blocs * 4,
                    height: n.blocs * 4,
                    depth_or_array_layers: 1,
                },
            );
        }
        false
    });
}

pub fn plugin(app: &mut App) {
    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render
        .init_resource::<EnAttente>()
        .add_systems(ExtractSchedule, extraire)
        .add_systems(Render, envoyer.in_set(RenderSystems::PrepareResources));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_niveaux_couvrent_la_couche_sans_trou() {
        let n = niveaux(1024);
        assert_eq!(n.len(), 11);
        assert!(n.windows(2).all(|w| w[0].debut + w[0].octets == w[1].debut));
        let total: usize = n.iter().map(|n| n.octets).sum();
        assert_eq!(total, 699_064, "chaîne BC1 d'une couche de 1024 px");
        assert_eq!(n.last().unwrap().blocs, 1);
    }
}
