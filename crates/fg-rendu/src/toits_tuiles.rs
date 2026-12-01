//! Tuiles des toits en pente : matériau étendu qui ajoute, par shader (`toits_tuiles.wesl`), des rangées de tuiles qui se
//! recouvrent, des joints décalés et une variation de ton, sans texture. Le pan est reconnu à sa pente (cosinus de
//! l'inclinaison entre 0,5 et 0,96) : ni les murs ni les toits plats ne sont touchés. Le motif s'efface avec la distance et
//! quand une tuile approche la taille d'un pixel. `--sans-tuiles` le coupe.
//!
//! Tailles (rangée de 0,34 m le long du pan, tuile de 0,26 m), contrastes et variation de ton sont des valeurs d'essai
//! **NON VÉRIFIÉES** (aucune mesure de tuile réelle), non comparées à des photos de toits.

use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use crate::RenderOrigin;
use crate::ground_detail::origin_vec;

/// Force par défaut du motif (1 = nominale) et distances (m) où il s'efface.
pub const DEFAULT_STRENGTH: f32 = 1.0;
pub const FADE_START_M: f32 = 40.0;
pub const FADE_END_M: f32 = 220.0;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct RoofTiles {
    /// x : force (0 = coupé), y : début du fondu (m), z : fin du fondu (m), w : réservé.
    #[uniform(100)]
    pub tune: Vec4,
    /// xy : origine de rendu en repère local (m) modulo 8192, zw : réservé.
    #[uniform(100)]
    pub origin: Vec4,
}

impl RoofTiles {
    pub fn new(strength: f32) -> Self {
        Self {
            tune: Vec4::new(strength.clamp(0.0, 2.0), FADE_START_M, FADE_END_M, 0.0),
            origin: Vec4::ZERO,
        }
    }
}

impl MaterialExtension for RoofTiles {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/toits_tuiles.wesl".into()
    }
}

/// Matériau des bâtiments : `StandardMaterial` (couleur de sommet, texture de façade) plus les tuiles.
pub type BuildingMaterial = ExtendedMaterial<StandardMaterial, RoofTiles>;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "toits_tuiles.wesl");
    app.add_plugins(MaterialPlugin::<BuildingMaterial>::default());
}

/// Suit l'origine de rendu (le motif est calculé en repère local : il ne saute pas quand l'origine est recentrée).
pub fn update_origin(origin: Res<RenderOrigin>, mut materials: ResMut<Assets<BuildingMaterial>>) {
    if !origin.is_changed() {
        return;
    }
    let v = origin_vec(origin.0);
    let ids: Vec<_> = materials.ids().collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.origin = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Constantes du shader.
    const ROW_H: f32 = 0.34;
    const TILE_W: f32 = 0.26;

    /// Miroir Rust des coordonnées de tuile du shader : `p` position locale (est, nord), `n` normale (x est, y haut, z = −nord
    /// en repère de rendu, donc `(n.x, -n.z)` en local). Renvoie (u, v) : v compte les rangées le long du pan, u les tuiles
    /// (décalées d'une demi-tuile à chaque rangée).
    fn tile_coords(p: Vec2, n: Vec3) -> (f32, f32) {
        let down = (Vec2::new(n.x, -n.z) + Vec2::new(1.0e-6, 0.0)).normalize();
        let side = Vec2::new(-down.y, down.x);
        let v = p.dot(down) / n.y.max(0.3) / ROW_H;
        let u = p.dot(side) / TILE_W + 0.5 * v.floor();
        (u, v)
    }

    fn pente(deg: f32, vers: Vec2) -> Vec3 {
        // Normale d'un pan incliné de `deg` degrés dont la descente part vers `vers` (local, est/nord) : composante horizontale
        // sin(deg) vers `vers`, verticale cos(deg) ; en repère de rendu z = −nord.
        let a = deg.to_radians();
        let h = vers.normalize() * a.sin();
        Vec3::new(h.x, a.cos(), -h.y)
    }

    #[test]
    fn une_rangee_de_tuiles_fait_la_longueur_visible_mesuree_le_long_du_pan() {
        for deg in [20.0f32, 30.0, 40.0] {
            let n = pente(deg, Vec2::new(0.3, -1.0));
            let down = Vec2::new(n.x, -n.z).normalize();
            // Distance horizontale correspondant à une rangée de 0,34 m MESURÉE LE LONG DU PAN : 0,34 × cos(inclinaison).
            let h = ROW_H * deg.to_radians().cos();
            let (_, v0) = tile_coords(Vec2::new(10.0, 20.0), n);
            let (_, v1) = tile_coords(Vec2::new(10.0, 20.0) + down * h, n);
            assert!((v1 - v0 - 1.0).abs() < 1e-3, "{deg}° : {}", v1 - v0);
        }
    }

    #[test]
    fn les_tuiles_ont_la_largeur_voulue_et_les_joints_sont_decales_d_une_demi_tuile() {
        let n = pente(30.0, Vec2::new(0.0, -1.0)); // descente vers le sud
        let down = Vec2::new(n.x, -n.z).normalize();
        let side = Vec2::new(-down.y, down.x);
        let p0 = Vec2::new(5.0, 7.0);
        // Même rangée : une tuile plus loin sur le côté = u + 1.
        let (u0, v0) = tile_coords(p0, n);
        let (u1, v1) = tile_coords(p0 + side * TILE_W, n);
        assert!((u1 - u0 - 1.0).abs() < 1e-3 && (v1 - v0).abs() < 1e-3);
        // Rangée suivante (une rangée plus bas dans la pente), même abscisse latérale : le joint est décalé d'une demi-tuile.
        let h = ROW_H * 30f32.to_radians().cos();
        let (ua, va) = tile_coords(p0, n);
        let (ub, vb) = tile_coords(p0 + down * h, n);
        assert!((vb - va - 1.0).abs() < 1e-3);
        assert!((ub - ua - 0.5).abs() < 1e-3, "décalage {}", ub - ua);
    }

    #[test]
    fn les_reglages_sont_bornes() {
        let t = RoofTiles::new(9.0);
        assert_eq!(t.tune.x, 2.0);
        assert_eq!(RoofTiles::new(-1.0).tune.x, 0.0);
        const { assert!(FADE_START_M < FADE_END_M) };
        assert_eq!(RoofTiles::new(DEFAULT_STRENGTH).tune.x, 1.0);
    }
}
