//! Les nuages de la météo, en imposteurs : chaque nuage est un amas de cartes face à la caméra qui suit la silhouette
//! calculée par `fg-atmo` (tranches de la montée de l'air, enclume, rideaux de pluie, tourbillon). Les cartes montrent un
//! cumulus « cuit » sous 6 élévations et 4 azimuts (`tools/nuages.py`) avec la lumière venant de six directions ; le
//! shader recompose le soleil du moment, coupe la base au niveau de condensation et l'assombrit selon l'épaisseur.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::primitives::Aabb,
    light::NotShadowCaster,
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef},
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use fg_sim::fg_atmo::{Cloud, Tranche, orage::Tornade};
use fg_sim::fg_base::{hash_cell, unit};

use crate::foret_textures::{Rgba, image_gpu};

/// Côté d'une vue de l'atlas (px), voir `tools/nuages.py`.
const CASE: usize = 192;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Cumulus {
    /// x : nombre de vues mélangées (1 ou 4).
    #[uniform(0)]
    pub reglage: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub lumiere_a: Handle<Image>,
    #[texture(3)]
    pub lumiere_b: Handle<Image>,
}

/// Le tube de condensation d'une tornade.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Tuba {
    #[uniform(0)]
    pub reglage: Vec4,
}

macro_rules! voile {
    ($type:ty, $shader:literal) => {
        impl Material for $type {
            fn vertex_shader() -> ShaderRef {
                $shader.into()
            }

            fn fragment_shader() -> ShaderRef {
                $shader.into()
            }

            fn alpha_mode(&self) -> AlphaMode {
                AlphaMode::Premultiplied
            }

            fn enable_prepass() -> bool {
                false
            }

            fn enable_shadows() -> bool {
                false
            }

            fn specialize(
                _: &MaterialPipeline,
                descriptor: &mut RenderPipelineDescriptor,
                _: &MeshVertexBufferLayoutRef,
                _: MaterialPipelineKey<Self>,
            ) -> Result<(), SpecializedMeshPipelineError> {
                descriptor.primitive.cull_mode = None;
                Ok(())
            }
        }
    };
}

voile!(Cumulus, "embedded://fg_rendu/nuages.wesl");
voile!(Tuba, "embedded://fg_rendu/tuba.wesl");

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "nuages.wesl");
    embedded_asset!(app, "tuba.wesl");
    app.add_plugins((
        MaterialPlugin::<Cumulus>::default(),
        MaterialPlugin::<Tuba>::default(),
    ));
}

/// De quoi créer les cartes d'un nuage.
#[derive(Resource)]
pub struct Fabrique {
    carte: Handle<Mesh>,
    materiau: Handle<Cumulus>,
    tuba: Handle<Tuba>,
}

impl Fabrique {
    /// `None` si les images ne sont pas là (le ciel retombe alors sur les boules).
    pub fn charger(
        meshes: &mut Assets<Mesh>,
        images: &mut Assets<Image>,
        materiaux: &mut Assets<Cumulus>,
        tubas: &mut Assets<Tuba>,
        compresse: bool,
        vues: f32,
    ) -> Option<Self> {
        let lire = |nom: &str| {
            Rgba::lire(&std::path::Path::new("assets/textures/nuages").join(nom))
                .map_err(|e| eprintln!("nuages : {e}"))
                .ok()
        };
        let (a, b) = (lire("cumulus_a.png")?, lire("cumulus_b.png")?);
        let lumiere_a = images.add(image_gpu(&a.mipmaps(CASE, false), false, compresse));
        let lumiere_b = images.add(image_gpu(&b.mipmaps(CASE, false), false, compresse));
        let carte = meshes.add(
            Mesh::new(PrimitiveTopology::TriangleList, default())
                .with_inserted_attribute(
                    Mesh::ATTRIBUTE_POSITION,
                    vec![
                        [-1.0f32, -1.0, 0.0],
                        [1.0, -1.0, 0.0],
                        [1.0, 1.0, 0.0],
                        [-1.0, 1.0, 0.0],
                    ],
                )
                .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3])),
        );
        let materiau = materiaux.add(Cumulus {
            reglage: Vec4::new(vues, 0.0, 0.0, 0.0),
            lumiere_a,
            lumiere_b,
        });
        let tuba = tubas.add(Tuba {
            reglage: Vec4::ZERO,
        });
        Some(Self {
            carte,
            materiau,
            tuba,
        })
    }

    /// Crée sous `parent` (placé à la base du nuage) les cartes et, s'il y en a une, la tornade. `proche` choisit le
    /// détail. `sol` = hauteur du sol sous la tornade par rapport à la base du nuage (négative).
    pub fn garnir(
        &self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        parent: Entity,
        c: &Cloud,
        proche: bool,
        sol: f32,
    ) {
        for carte in amas(c, proche) {
            self.poser(commands, parent, carte);
        }
        let Some(t) = c.tornade else { return };
        let au_sol = Vec3::new((t.x - c.x) as f32, sol, -((t.y - c.y) as f32));
        if let Some(mesh) = tube(&t, -sol) {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(self.tuba.clone()),
                Transform::from_translation(au_sol),
                NotShadowCaster,
                ChildOf(parent),
            ));
        }
        // Buisson de débris : le vent du tourbillon soulève le sol même quand le tuba ne le touche pas.
        if t.vitesse > 35.0 {
            for k in 0..16 {
                let h = |s: i64| unit(hash_cell(91, c.id as i64, k, s)) as f32;
                let a = h(0) * std::f32::consts::TAU;
                let r = t.coeur as f32 * (0.3 + 3.0 * h(1));
                let large = t.coeur as f32 * (2.0 + 2.0 * h(2));
                let haut = large * (0.5 + 0.5 * h(3));
                let carte = Carte {
                    place: Transform::from_translation(
                        au_sol + Vec3::new(a.cos() * r, 0.3 * haut, a.sin() * r),
                    )
                    .with_scale(Vec3::new(large, haut, large)),
                    etiquette: etiquette(Matiere::Poussiere, k as u32, h(4), 1.0, 0.3, 100.0),
                };
                self.poser(commands, parent, carte);
            }
        }
    }

    fn poser(&self, commands: &mut Commands, parent: Entity, carte: Carte) {
        commands.spawn((
            Mesh3d(self.carte.clone()),
            MeshMaterial3d(self.materiau.clone()),
            carte.place,
            MeshTag::new(carte.etiquette),
            Aabb::from_min_max(Vec3::splat(-1.2), Vec3::splat(1.2)),
            NotShadowCaster,
            ChildOf(parent),
        ));
    }
}

/// Ce qui change quand le nuage doit être reconstruit : valeurs arrondies pour ne pas le refaire à chaque image.
pub fn signature(c: &Cloud, proche: bool) -> u64 {
    let pas = |v: f64, p: f64| (v / p).round() as i64;
    let a = hash_cell(
        5,
        pas(c.thickness, 120.0),
        pas(c.radius, 60.0),
        pas(c.enclume, 900.0),
    );
    let tornade = c.tornade.map_or(0, |t| 1 + pas(t.vitesse, 8.0));
    // Jamais 0 : c'est la marque d'un emplacement vide.
    hash_cell(
        a,
        pas(c.pluie, 0.15),
        pas(c.vie, 0.2),
        tornade * 2 + i64::from(proche),
    ) | 1
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Matiere {
    Corps = 0,
    Enclume = 1,
    Pluie = 2,
    Poussiere = 3,
}

/// Étiquette d'une carte, décodée par `nuages.wesl` : forme (2 bits), rotation (5), éclat (2), matière (2), vigueur (3),
/// hauteur du centre au-dessus de la base rapportée à la hauteur de la carte (9, au 1/16), épaisseur du nuage (9, ×100 m).
fn etiquette(m: Matiere, forme: u32, h: f32, vigueur: f32, ratio: f32, epaisseur: f64) -> u32 {
    let tour = (h * 31.0) as u32;
    let eclat = (h * 977.0) as u32 % 4;
    (forme & 3)
        | (tour & 31) << 2
        | eclat << 7
        | (m as u32) << 9
        | ((vigueur.clamp(0.0, 1.0) * 7.0).round() as u32) << 11
        | ((ratio * 16.0).round().clamp(0.0, 511.0) as u32) << 14
        | ((epaisseur / 100.0).round().clamp(0.0, 511.0) as u32) << 23
}

struct Carte {
    place: Transform,
    etiquette: u32,
}

/// Tranche à la hauteur `h` au-dessus de la base.
fn tranche(c: &Cloud, h: f64) -> Tranche {
    let t = &c.tranches;
    let i = t
        .iter()
        .rposition(|x| x.h <= h)
        .unwrap_or(0)
        .min(t.len() - 2);
    let (a, b) = (t[i], t[i + 1]);
    let k = if b.h > a.h {
        ((h - a.h) / (b.h - a.h)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let l = |x: f64, y: f64| x + (y - x) * k;
    Tranche {
        h,
        rayon: l(a.rayon, b.rayon),
        dx: l(a.dx, b.dx),
        dy: l(a.dy, b.dy),
    }
}

/// Disposition des cartes d'un nuage (repère du parent : x est, y haut, z sud, origine à la base sous le centre).
fn amas(c: &Cloud, proche: bool) -> Vec<Carte> {
    let mut out = Vec::new();
    let mut n = 0i64;
    let mut hasard = || {
        n += 1;
        unit(hash_cell(83, c.id as i64, n, 0)) as f32
    };
    let epais = c.thickness.max(60.0);
    let moyen =
        (c.tranches.iter().map(|t| t.rayon).sum::<f64>() / c.tranches.len() as f64).max(40.0);
    let couches = (epais / (moyen * 0.85))
        .round()
        .clamp(1.0, if proche { 16.0 } else { 6.0 }) as usize;
    let mut carte = |m: Matiere, pos: Vec3, large: f32, haut: f32, vigueur: f32, h: f32| {
        out.push(Carte {
            place: Transform::from_translation(pos).with_scale(Vec3::new(large, haut, large)),
            etiquette: etiquette(
                m,
                (h * 4096.0) as u32,
                h,
                vigueur,
                pos.y.max(0.0) / haut.max(1.0),
                epais,
            ),
        });
    };
    let vie = c.vie as f32;
    for j in 0..couches {
        let h = epais * (j as f64 + 0.5) / couches as f64;
        let t = tranche(c, h);
        let r = (t.rayon * 1.25).max(45.0) as f32;
        let centre = Vec3::new(t.dx as f32, h as f32, -t.dy as f32);
        // Hauteur d'une carte : recouvre largement ses voisines, sans devenir un fil sur un nuage plat.
        let haut = ((epais / couches as f64) as f32 * 2.4).clamp(1.1 * r, 2.2 * r);
        // La base cuite est à −0,2 du centre : la première couche pose sur la base.
        let y = if j == 0 { 0.2 * haut } else { centre.y };
        carte(
            Matiere::Corps,
            Vec3::new(centre.x, y, centre.z),
            r * 1.55,
            haut,
            vie,
            hasard(),
        );
        // Les gros nuages sont faits de cartes plus nombreuses et plus petites : des bourgeons, pas un aplat flou.
        let autour = if proche {
            (3 + (r / 350.0) as usize).min(9)
        } else {
            2
        };
        let taille = if r > 900.0 { 0.75 } else { 1.0 };
        let depart = hasard() * std::f32::consts::TAU;
        for k in 0..autour {
            let a = depart + (k as f32 + 0.5 * hasard()) / autour as f32 * std::f32::consts::TAU;
            let d = r * (0.45 + 0.35 * hasard());
            let large = r * (0.7 + 0.45 * hasard()) * taille;
            let haut_k = haut * (0.6 + 0.45 * hasard());
            let decale = hasard() - 0.5;
            let y = if j == 0 {
                0.2 * haut_k
            } else {
                centre.y + decale * haut * 0.5
            };
            carte(
                Matiere::Corps,
                Vec3::new(centre.x + a.cos() * d, y, centre.z + a.sin() * d),
                large,
                haut_k,
                vie,
                hasard(),
            );
        }
    }
    let sens = Vec3::new(c.sens.0 as f32, 0.0, -c.sens.1 as f32);
    let travers = Vec3::new(-sens.z, 0.0, sens.x);
    let dessus = tranche(c, epais);
    let sommet = Vec3::new(dessus.dx as f32, epais as f32, -dessus.dy as f32);
    if c.enclume > 0.0 {
        // Enclume : voile plat étalé sous le vent au sommet, qui s'élargit en s'éloignant.
        let long = c.enclume as f32;
        let nombre = if proche { 26 } else { 10 };
        for k in 0..nombre {
            let s = (k as f32 + hasard()) / nombre as f32;
            let le_long = -0.15 * long + 1.15 * long * s;
            let ecart = (hasard() - 0.5) * (c.radius as f32 * 2.0 + 0.7 * long * s);
            let large = c.radius as f32 * (0.9 + 1.6 * s) + long * 0.08;
            let haut = large * (0.22 + 0.12 * hasard());
            let creux = haut * 0.3 + 300.0 * hasard();
            carte(
                Matiere::Enclume,
                sommet + sens * le_long + travers * ecart - Vec3::Y * creux,
                large,
                haut,
                1.0 - 0.6 * s,
                hasard(),
            );
        }
    }
    if c.pluie > 0.05 {
        // Rideaux de pluie sous la base, du côté sous le vent.
        let r = c.radius as f32;
        let nombre = if proche { 14 } else { 5 };
        let bas = -(c.base_agl as f32);
        for k in 0..nombre {
            let a = (k as f32 + hasard()) / nombre as f32 * std::f32::consts::TAU;
            let d = r * 0.7 * hasard().sqrt();
            let pied = sens * r * 0.8 + Vec3::new(a.cos() * d, 0.0, a.sin() * d);
            carte(
                Matiere::Pluie,
                pied + Vec3::Y * (0.5 * bas),
                r * (0.35 + 0.35 * hasard()),
                -0.5 * bas,
                c.pluie as f32,
                hasard(),
            );
        }
    }
    out
}

/// Tube de condensation d'une tornade (repère local : sol à y = 0, base du nuage à `hauteur`). La forme suit la
/// dépression du tourbillon : `None` si elle ne condense nulle part.
fn tube(t: &Tornade, hauteur: f32) -> Option<Mesh> {
    const ANNEAUX: usize = 40;
    const COTES: usize = 28;
    let coeur = t.coeur as f32;
    let mut pos = Vec::new();
    let mut normales = Vec::new();
    let mut uv = Vec::new();
    for i in 0..=ANNEAUX {
        let v = i as f32 / ANNEAUX as f32;
        // Le haut du tube entre dans le nuage, où son bord disparaît.
        let z = v * hauteur * 1.08;
        let Some(r) = t.rayon_condense(f64::from(z.min(hauteur)), f64::from(hauteur)) else {
            continue;
        };
        // Le tube s'évase en se raccordant au nuage et ondule un peu près du sol.
        let r = (r as f32).min(3.0 * coeur).max(2.0 * coeur * v.powi(8));
        let ondule = Vec2::new((v * 7.3).sin(), (v * 5.1).cos()) * coeur * 0.8 * (1.0 - v);
        for j in 0..=COTES {
            let u = j as f32 / COTES as f32;
            let (s, c) = (u * std::f32::consts::TAU).sin_cos();
            pos.push([ondule.x + c * r, z, ondule.y + s * r]);
            normales.push([c, 0.0, s]);
            uv.push([u, v]);
        }
    }
    let rangs = pos.len() / (COTES + 1);
    if rangs < 2 {
        return None;
    }
    let mut indices = Vec::new();
    for i in 0..rangs - 1 {
        for j in 0..COTES {
            let a = (i * (COTES + 1) + j) as u32;
            let b = a + (COTES + 1) as u32;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normales)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_sim::fg_atmo::{Atmosphere, Conditions, ciel::Ciel};

    fn nuages(c: Conditions) -> Vec<Cloud> {
        Atmosphere::new(11, c).cumulus_in((-40_000.0, -40_000.0, 40_000.0, 40_000.0), 7_200.0)
    }

    fn orageux() -> Conditions {
        Conditions {
            zi: 2_000.0,
            lcl: 900.0,
            wstar: 2.5,
            trigger: 0.9,
            wind: (0.0, 8.0),
            ciel: Ciel {
                t_sol: 30.0,
                inversion: 0.3,
                gradient: 7.5,
                humidite: 0.7,
                ..Ciel::default()
            },
            ..Conditions::belle_journee()
        }
    }

    #[test]
    fn les_cartes_suivent_la_meteo() {
        let beau = nuages(Conditions::belle_journee());
        assert!(!beau.is_empty());
        let petites = amas(&beau[0], true);
        assert!((2..=60).contains(&petites.len()), "{}", petites.len());
        let orage = nuages(orageux());
        let grand = orage
            .iter()
            .max_by(|a, b| a.thickness.total_cmp(&b.thickness))
            .expect("un nuage");
        let cartes = amas(grand, true);
        assert!(cartes.len() > 3 * petites.len(), "{}", cartes.len());
        let haut = cartes
            .iter()
            .map(|c| c.place.translation.y)
            .fold(0.0, f32::max);
        assert!(f64::from(haut) > 0.7 * grand.thickness);
        assert!(amas(grand, false).len() < cartes.len());
    }

    #[test]
    fn l_etiquette_garde_la_matiere_et_l_epaisseur() {
        let e = etiquette(Matiere::Pluie, 2, 0.5, 1.0, 3.25, 7_300.0);
        assert_eq!(e & 3, 2);
        assert_eq!((e >> 9) & 3, Matiere::Pluie as u32);
        assert_eq!((e >> 11) & 7, 7);
        assert_eq!((e >> 14) & 511, 52);
        assert_eq!(e >> 23, 73);
    }

    #[test]
    fn le_tube_descend_plus_bas_quand_la_tornade_force() {
        let mut t = Tornade {
            x: 0.0,
            y: 0.0,
            vitesse: 50.0,
            coeur: 80.0,
        };
        let pied = |m: &Mesh| {
            m.attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|a| a.as_float3())
                .map(|p| p.iter().map(|p| p[1]).fold(f32::MAX, f32::min))
                .unwrap_or(f32::MAX)
        };
        let faible = tube(&t, 900.0).expect("tuba");
        assert!(pied(&faible) > 500.0);
        t.vitesse = 100.0;
        assert!(pied(&tube(&t, 900.0).expect("tornade")) < 1.0);
    }
}
