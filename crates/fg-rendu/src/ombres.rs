//! Ombres des nuages : une carte vue de dessus, centrée sur le planeur, recalculée toutes les quelques secondes à partir
//! des nuages réels de l'atmosphère et de la direction du soleil. Le sol et la forêt la lisent ; le planeur s'assombrit
//! quand il passe dessous. Un pilote lit les ascendances à ces ombres : elles doivent être au bon endroit.

use bevy::{
    asset::{RenderAssetUsages, uuid_handle},
    image::{ImageSampler, ImageSamplerDescriptor},
    math::DVec2,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use fg_sim::fg_atmo::Cloud;

/// Côté de la carte en pixels et en mètres.
const COTE: usize = 512;
const PORTEE_M: f64 = 40_000.0;
/// Intervalle entre deux calculs (s).
const PERIODE_S: f64 = 3.0;
/// Part de lumière retirée par l'ombre la plus dense.
const FORCE: f32 = 0.5;

pub const CARTE: Handle<Image> = uuid_handle!("6f1d9c1a-0b7e-4f51-9a3c-2c9d9f0b7a11");

#[derive(Resource, Default)]
pub struct Ombres {
    /// Centre de la carte (repère local : est, nord) et instant du calcul (s).
    centre: DVec2,
    instant: Option<f64>,
    pixels: Vec<u8>,
    /// Compte les recalculs : les matériaux doivent alors reprendre la texture.
    pub version: u32,
}

impl Ombres {
    /// `xy` : centre en repère de rendu (x, z), z : 1 / côté, w : force. Le vent a fait dériver les nuages depuis le calcul.
    pub fn uniforme(
        &self,
        origine: fg_sim::fg_base::DVec3,
        vent: (f64, f64),
        instant: f64,
    ) -> Vec4 {
        let Some(depuis) = self.instant else {
            return Vec4::ZERO;
        };
        let derive = DVec2::new(vent.0, vent.1) * 0.8 * (instant - depuis);
        let c = self.centre + derive;
        Vec4::new(
            (c.x - origine.x) as f32,
            -(c.y - origine.y) as f32,
            (1.0 / PORTEE_M) as f32,
            FORCE,
        )
    }

    /// Ombre (0..1) au point local `(est, nord)`.
    pub fn a(&self, x: f64, y: f64) -> f32 {
        let u = ((x - self.centre.x) / PORTEE_M + 0.5) * COTE as f64;
        let v = (0.5 - (y - self.centre.y) / PORTEE_M) * COTE as f64;
        if u < 0.0 || v < 0.0 || u >= COTE as f64 || v >= COTE as f64 {
            return 0.0;
        }
        self.pixels
            .get(v as usize * COTE + u as usize)
            .map_or(0.0, |&p| f32::from(p) / 255.0)
    }

    /// Peint les ombres des nuages. `soleil` : direction vers le soleil en repère de rendu (x est, y haut, z sud).
    fn peindre(&mut self, centre: DVec2, nuages: &[Cloud], soleil: Vec3) {
        self.centre = centre;
        self.pixels.clear();
        self.pixels.resize(COTE * COTE, 0);
        if soleil.y <= 0.02 {
            return;
        }
        // Déplacement de l'ombre au sol par mètre de hauteur.
        let pente =
            -DVec2::new(f64::from(soleil.x), f64::from(-soleil.z)) / f64::from(soleil.y.max(0.15));
        for c in nuages {
            let pied = DVec2::new(c.x, c.y) + pente * c.base_agl;
            let dense = (0.45 + c.thickness / 4_000.0).min(0.95) * c.vie;
            let tours: &[usize] = if c.thickness > 1_500.0 {
                &[1, 3, 5, 6]
            } else {
                &[2]
            };
            for &i in tours {
                let t = c.tranches[i];
                let p = pied + DVec2::new(t.dx, t.dy) + pente * t.h;
                self.disque(p, (t.rayon * 1.35).max(70.0), dense);
            }
            if c.enclume > 0.0 {
                let sens = DVec2::new(c.sens.0, c.sens.1);
                for k in 1..5 {
                    let le_long = c.enclume * f64::from(k) / 5.0;
                    let p = pied + pente * c.thickness + sens * le_long;
                    self.disque(p, c.radius + 0.25 * le_long, 0.4);
                }
            }
            if c.pluie > 0.05 {
                let p = DVec2::new(c.x, c.y) + DVec2::new(c.sens.0, c.sens.1) * c.radius * 0.8;
                self.disque(p, c.radius, 0.8 * c.pluie);
            }
        }
    }

    fn disque(&mut self, centre: DVec2, rayon: f64, opacite: f64) {
        let pas = PORTEE_M / COTE as f64;
        let cu = ((centre.x - self.centre.x) / PORTEE_M + 0.5) * COTE as f64;
        let cv = (0.5 - (centre.y - self.centre.y) / PORTEE_M) * COTE as f64;
        let r = rayon / pas;
        let borne = |v: f64| v.clamp(0.0, COTE as f64) as usize;
        let marge = r * 1.2 + 1.0;
        for v in borne(cv - marge)..borne(cv + marge) {
            for u in borne(cu - marge)..borne(cu + marge) {
                let d = ((u as f64 + 0.5 - cu).hypot(v as f64 + 0.5 - cv)) / r.max(0.5);
                let k = ((1.2 - d) / 0.6).clamp(0.0, 1.0);
                let a = (opacite * k * k * (3.0 - 2.0 * k) * 255.0) as u8;
                let p = &mut self.pixels[v * COTE + u];
                *p = (*p).max(a);
            }
        }
    }
}

fn image(pixels: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: COTE as u32,
            height: COTE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image
}

/// La carte existe dès le départ (vide) : un matériau qui la référence peut toujours être préparé.
pub fn plugin(app: &mut App) {
    app.init_resource::<Ombres>();
    if let Some(mut images) = app.world_mut().get_resource_mut::<Assets<Image>>() {
        let _ = images.insert(CARTE.id(), image(vec![0; COTE * COTE]));
    }
}

/// Recalcule la carte toutes les quelques secondes.
pub fn cuire(
    clock: Res<crate::Clock>,
    soleil: Res<crate::sky::SunState>,
    mut ombres: ResMut<Ombres>,
    mut images: ResMut<Assets<Image>>,
) {
    let t = clock.cur.time;
    if ombres.instant.is_some_and(|i| (t - i).abs() < PERIODE_S) {
        return;
    }
    let _prof = crate::prof::scope("ombres::cuire");
    let g = DVec2::new(clock.cur.pos.x, clock.cur.pos.y);
    let demi = 0.5 * PORTEE_M;
    let nuages = if std::env::var_os("FG_SANS_NUAGES").is_some() {
        Vec::new()
    } else {
        clock.sim.atmo.cumulus_in(
            (g.x - demi, g.y - demi, g.x + demi, g.y + demi),
            clock.sim.time(),
        )
    };
    ombres.peindre(g, &nuages, soleil.dir);
    ombres.instant = Some(t);
    ombres.version = ombres.version.wrapping_add(1);
    if let Err(e) = images.insert(CARTE.id(), image(ombres.pixels.clone())) {
        warn!("carte des ombres : {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_sim::fg_atmo::{Atmosphere, Conditions};

    #[test]
    fn l_ombre_tombe_a_l_oppose_du_soleil() {
        let nuages = Atmosphere::new(5, Conditions::belle_journee())
            .cumulus_in((-10_000.0, -10_000.0, 10_000.0, 10_000.0), 5_000.0);
        let c = *nuages
            .iter()
            .max_by(|a, b| a.radius.total_cmp(&b.radius))
            .expect("un nuage");
        let mut o = Ombres::default();
        // Soleil à la verticale puis à 45° à l'est.
        o.peindre(DVec2::ZERO, &[c], Vec3::Y);
        let t = c.tranches[2];
        assert!(o.a(c.x + t.dx, c.y + t.dy) > 0.2);
        o.peindre(DVec2::ZERO, &[c], Vec3::new(1.0, 1.0, 0.0).normalize());
        let h = c.base_agl + t.h;
        assert!(o.a(c.x + t.dx - h, c.y + t.dy) > 0.2);
        assert_eq!(o.a(c.x + t.dx + h, c.y + t.dy), 0.0);
        // La nuit : aucune ombre.
        o.peindre(DVec2::ZERO, &[c], -Vec3::Y);
        assert_eq!(o.a(c.x, c.y), 0.0);
    }
}
