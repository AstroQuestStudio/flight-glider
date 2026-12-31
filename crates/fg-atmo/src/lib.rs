//! Atmosphère : `air(position, temps) → vent 3D`.
//!
//! Les thermiques sont tirés **sans état** depuis (graine, cellule, créneau) : on peut interroger n'importe quel
//! point à n'importe quel instant, dans n'importe quel ordre, et on retrouve la même réponse (ADR 0004 §2.5).
//!
//! État des chiffres : le profil vertical vient d'Allen (2006) tel que cité dans `docs/recherche/08` §4.1 (non relu à la
//! source ici). La forme horizontale (gaussienne + anneau de compensation), l'amplitude de cœur (1,3 w*) et
//! l'espacement des cellules (1,5 zi) sont des **hypothèses** de ce premier jet, à caler sur des traces IGC (Q4).

use ciel::{Ciel, Colonne, Genre, Sondage, vent};
use std::sync::Arc;

use fg_base::{DVec3, Ground, SURFACE_MAX, Surface, hash_cell, splitmix64, unit};

pub mod ciel;
pub mod climate;
mod oiseaux;
pub mod orage;
mod poussiere;
pub mod sun;
pub mod turbulence;
pub mod wake;

pub use oiseaux::Buse;
pub use poussiere::Poussiere;

/// Durée d'un créneau de naissance (s) et durée de vie maximale d'un thermique (s).
const SLOT: f64 = 600.0;
const MAX_LIFE: f64 = 1_500.0;
/// Nombre de classes de thermiques pour lesquelles la montée est calculée d'avance.
const CLASSES: usize = 8;
/// Un thermique dérive à cette fraction du vent moyen de la couche (hypothèse).
const DRIFT: f64 = 0.8;
/// Hauteur (fraction de la couche) où l'axe d'une ascendance passe par son centre `(x, y)` : le maximum du profil.
const AXE_REF: f64 = 0.4;
/// Pas d'intégration de la penche de l'axe.
const AXE_PAS: usize = 8;

/// Décalage horizontal de l'axe d'une ascendance d'intensité `force` à la hauteur `agl`, à partir de la penche `p`
/// (voir [`Atmosphere::penche`]) ; `ecart` = hauteur depuis la référence. Borné à 45°.
fn decalage_axe(p: (f64, f64), force: f64, ecart: f64) -> (f64, f64) {
    // L'air monte dans la colonne à une fraction de l'intensité de référence, jamais moins de 1 m/s (hypothèses).
    let w = (0.8 * force).max(1.0);
    let (x, y) = (p.0 / w, p.1 / w);
    let d = libm::hypot(x, y);
    let max = ecart.abs();
    if d > max {
        (x * max / d, y * max / d)
    } else {
        (x, y)
    }
}
/// Organisation à moyenne échelle de la convection : des paquets de cumulus et des trouées bleues, portés par le vent.
/// Taille des paquets (m) et bornes du facteur, de moyenne 1, sur le déclenchement et la force (réglés à l'œil, NON
/// VÉRIFIÉS).
const PAQUET_M: f64 = 7_000.0;
const PAQUET_MIN: f64 = 0.25;
const PAQUET_MAX: f64 = 1.75;

/// Conditions du jour. Valeurs d'essai ; la table de climat par zone (ERA5) les remplacera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditions {
    /// Hauteur de la couche convective (m au-dessus du sol).
    pub zi: f64,
    /// Vitesse convective w* (m/s).
    pub wstar: f64,
    /// Vent moyen à 10 m (m/s), composantes est, nord.
    pub wind: (f64, f64),
    /// Part des cellules qui produisent un thermique (0..1), liée au potentiel de déclenchement.
    pub trigger: f64,
    /// Niveau de condensation (m au-dessus du sol) : des cumulus se forment quand `zi` le dépasse.
    pub lcl: f64,
    /// Multiplicateur de l'intensité de la turbulence (0 = air lisse, 1 = convective normale, 2 = très agité).
    pub turbulence: f64,
    /// L'air au-dessus de la couche et le vent en altitude : ce qui décide de la forme des nuages.
    pub ciel: Ciel,
}

impl Conditions {
    /// Belle journée d'été de plaine, thermiques à 2 m/s environ, cumulus à 1 700 m.
    pub fn belle_journee() -> Self {
        Self {
            zi: 1_800.0,
            wstar: 2.0,
            wind: (3.0, 1.0),
            trigger: 0.75,
            lcl: 1_700.0,
            turbulence: 1.0,
            ciel: Ciel::default(),
        }
    }
    /// Journée lourde d'été : air instable et humide en altitude, des cumulonimbus se développent.
    pub fn orageuse() -> Self {
        Self {
            zi: 2_000.0,
            wstar: 2.5,
            wind: (4.0, 6.0),
            trigger: 0.9,
            lcl: 1_100.0,
            turbulence: 1.4,
            ciel: Ciel {
                t_sol: 30.0,
                inversion: 0.3,
                gradient: 7.5,
                humidite: 0.7,
                ..Ciel::default()
            },
        }
    }
    /// La même, avec une base basse et un vent fort qui tourne avec la hauteur : des tornades deviennent possibles.
    pub fn tornadique() -> Self {
        let mut c = Self::orageuse();
        c.lcl = 800.0;
        c.wind = (0.0, 9.0);
        c.ciel.vent_haut = Some([(13.0, 13.0), (21.0, 6.0), (34.0, 0.0)]);
        c
    }
    /// Air calme, sans thermique ni vent : sert aux tests de polaire.
    pub fn air_calme() -> Self {
        Self {
            zi: 1_000.0,
            wstar: 0.0,
            wind: (0.0, 0.0),
            trigger: 0.0,
            lcl: 1.0e9,
            turbulence: 0.0,
            ciel: Ciel::default(),
        }
    }
}

/// Air en un point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    /// Vent total (m/s) : horizontal + vertical (z > 0 = ascendance).
    pub wind: DVec3,
    /// Part thermique de l'ascendance (m/s), pour l'affichage et la mise au point.
    pub thermal_w: f64,
    /// Part de pente (m/s).
    pub slope_w: f64,
    /// Rafale de turbulence (m/s), déjà incluse dans `wind`.
    pub gust: DVec3,
}

/// Un thermique vivant à l'instant demandé.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thermal {
    /// Identité stable (hachage de la cellule et du créneau de naissance) : la même pendant toute la vie du thermique.
    pub id: u64,
    /// Position du centre dans le plan (m), dérive comprise.
    pub x: f64,
    pub y: f64,
    /// Âge et durée de vie (s).
    pub age: f64,
    pub life: f64,
    /// Intensité de référence (m/s) avant enveloppe de vie et profil vertical.
    pub strength: f64,
    /// Enveloppe de vie, 0 → 1 → 0.
    pub envelope: f64,
}

/// Un thermique vu pour l'affichage (touche « O » du client) : où il est, quelle montée il donne, quelle taille il a.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThermalView {
    /// Identité stable (la même que celle du nuage qui le surmonte).
    pub id: u64,
    pub x: f64,
    pub y: f64,
    /// Montée au centre à la hauteur où le profil est maximal (m/s), enveloppe de vie comprise.
    pub core_w: f64,
    /// Rayon du noyau à mi-couche (m).
    pub radius_mid: f64,
    /// Sommet de la couche convective (m au-dessus du sol) et base du nuage (m au-dessus du sol), s'il y en a un.
    pub top_agl: f64,
    pub cloud_base_agl: Option<f64>,
    /// Intensité de référence (m/s) : elle fixe la penche de l'axe, voir [`Atmosphere::axe_thermique`].
    pub force: f64,
}

/// Nombre de tranches qui décrivent la silhouette d'un nuage.
pub const TRANCHES: usize = 8;

/// Une tranche de la silhouette : hauteur au-dessus de la base, rayon et décalage sous le vent (m).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tranche {
    pub h: f64,
    pub rayon: f64,
    pub dx: f64,
    pub dy: f64,
}

/// Un nuage convectif : sa forme sort de la montée de l'air dans le sondage du jour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    /// Identité du thermique ou de la cellule qui l'alimente (stable pendant la vie du nuage).
    pub id: u64,
    pub x: f64,
    pub y: f64,
    /// Hauteur de la base au-dessus du sol (m) et épaisseur (m).
    pub base_agl: f64,
    pub thickness: f64,
    pub radius: f64,
    pub genre: Genre,
    pub tranches: [Tranche; TRANCHES],
    /// Pluie (0..1), vie restante (0..1 : un nuage mourant s'effiloche).
    pub pluie: f64,
    pub vie: f64,
    /// Rayon de l'enclume (m) et direction (est, nord) où elle s'étale.
    pub enclume: f64,
    pub sens: (f64, f64),
    pub tornade: Option<orage::Tornade>,
}

impl Cloud {
    /// Découpe la colonne jusqu'à `epaisseur` ; `large` = rapport entre la tour et le panache de la colonne.
    fn depuis(
        id: u64,
        (x, y): (f64, f64),
        base: f64,
        epaisseur: f64,
        radius: f64,
        col: &Colonne,
        large: f64,
    ) -> Self {
        let haut = col.a(base + epaisseur);
        let tranches = std::array::from_fn(|i| {
            let h = epaisseur * i as f64 / (TRANCHES - 1) as f64;
            let n = col.a(base + h);
            // Base plate et large, tour qui suit le panache, sommet arrondi.
            let s = h / epaisseur;
            let dome = (1.0 - s * s * s * s).max(0.0).sqrt().max(0.25);
            Tranche {
                h,
                // Un nuage haut est nourri par plusieurs panaches serrés : jamais un fil (hypothèse : rayon d'au moins
                // un cinquième de l'épaisseur).
                rayon: (n.rayon * large).max(0.2 * epaisseur) * dome,
                dx: n.dx,
                dy: n.dy,
            }
        });
        let t_sommet = col.t_sommet + (col.sommet() - haut.z) * 0.0065;
        Self {
            id,
            x,
            y,
            base_agl: base,
            thickness: epaisseur,
            radius: radius.max(0.2 * epaisseur),
            genre: Genre::de(epaisseur, t_sommet),
            tranches,
            pluie: 0.0,
            vie: 1.0,
            enclume: 0.0,
            sens: (1.0, 0.0),
            tornade: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Atmosphere {
    pub seed: u64,
    pub cond: Conditions,
    /// Champ de turbulence, construit une fois depuis la graine.
    turb: turbulence::Turbulence,
    /// Montées dans le sondage du jour, des thermiques les plus faibles aux plus forts (calculées une fois).
    colonnes: Vec<Colonne>,
    /// Montée d'un large courant d'orage, si le jour permet la convection profonde.
    orage: Option<Colonne>,
    /// Indice de tornade du jour.
    pub stp: f64,
    /// Nature du sol, si elle est connue : elle favorise ou étouffe les thermiques à leur naissance.
    pub surface: Option<Arc<dyn Surface>>,
}

/// Profil vertical d'Allen (2006) normalisé à 1 au maximum : (s)^(1/3) · (1 − 1,1 s) / 0,4576, s = z/zi.
fn allen_profile(s: f64) -> f64 {
    if s <= 0.0 || s >= 1.1 {
        return 0.0;
    }
    libm::cbrt(s) * (1.0 - 1.1 * s) / 0.4576
}

/// Rayon du thermique à la hauteur relative s (Allen 2006, cité en `08` §4.1).
fn allen_radius(s: f64, zi: f64) -> f64 {
    let s = s.clamp(0.02, 1.0);
    (0.102 * libm::cbrt(s) * (1.0 - 0.25 * s) * zi).max(10.0)
}

impl Atmosphere {
    pub fn new(seed: u64, cond: Conditions) -> Self {
        // Échelle d'intégrale de la turbulence convective ≈ un tiers de la hauteur de couche (estimation).
        let turb = turbulence::Turbulence::new(seed ^ 0x5EED, (0.35 * cond.zi).max(150.0));
        let convective = cond.wstar > 0.0 && cond.trigger > 0.0 && cond.lcl < 5_000.0;
        let mut colonnes = Vec::new();
        let (mut orage, mut stp) = (None, 0.0);
        if convective {
            let sondage = Sondage::new(cond.zi, cond.lcl, &cond.ciel);
            let vent_a = |z| vent(cond.wind, &cond.ciel, z);
            if cond.zi > cond.lcl {
                colonnes = (0..CLASSES)
                    .map(|k| {
                        let f = k as f64 / (CLASSES - 1) as f64;
                        let rayon = allen_radius(0.8, cond.zi) * (0.8 + 0.8 * f);
                        sondage.colonne(rayon, cond.wstar * (0.7 + 0.8 * f), vent_a)
                    })
                    .collect();
                let col = sondage.colonne(1_500.0, (1.6 * cond.wstar).max(2.0), vent_a);
                if col.sommet() - col.base() > 5_000.0 {
                    stp = ciel::indice_tornade(sondage.cape(), cond.lcl, vent_a);
                    orage = Some(col);
                }
            }
        }
        Self {
            seed,
            cond,
            turb,
            colonnes,
            orage,
            stp,
            surface: None,
        }
    }

    /// Écart type (m/s) de la turbulence à `agl` mètres du sol : convective (Lenschow) et mécanique près du sol
    /// (10 % du vent moyen, décroissant sur 300 m ; estimation).
    fn gust_sigma(&self, agl: f64, wind_speed: f64) -> f64 {
        let c = &self.cond;
        let convective = turbulence::sigma_w(c.wstar, agl, c.zi);
        let mechanical = 0.10 * wind_speed * libm::exp(-agl.max(0.0) / 300.0);
        c.turbulence * (convective * convective + mechanical * mechanical).sqrt()
    }

    /// Vent horizontal moyen à la hauteur `agl` : profil du jour, sinon cisaillement linéaire (+50 % à 3 000 m).
    pub fn mean_wind(&self, agl: f64) -> (f64, f64) {
        vent(self.cond.wind, &self.cond.ciel, agl)
    }

    /// Air au point `pos` (z = altitude absolue) à l'instant `t` (s depuis le début du scénario).
    pub fn air(&self, pos: DVec3, t: f64, ground: &dyn Ground) -> Air {
        let gh = ground.height(pos.x, pos.y);
        let agl = pos.z - gh;
        let (wx, wy) = self.mean_wind(agl.max(0.0));

        let thermal_w = self.thermal_w(pos.x, pos.y, agl, t);

        // Portance de pente : composante du vent normale au relief, qui décroît avec la hauteur sol.
        let (gx, gy) = ground.gradient(pos.x, pos.y, 25.0);
        let slope_w = if agl > 0.0 {
            (wx * gx + wy * gy) * libm::exp(-agl / 250.0)
        } else {
            0.0
        };

        // Turbulence : champ figé advecté par le vent moyen ; au sol (agl ≤ 0) la rafale est nulle.
        let gust = if agl > 0.0 {
            let sigma = self.gust_sigma(agl, (wx * wx + wy * wy).sqrt());
            self.turb.sample(pos, t, DVec3::new(wx, wy, 0.0), sigma)
        } else {
            DVec3::ZERO
        };

        let orages = if agl > 0.0 {
            self.vent_orages(pos.x, pos.y, agl, t)
        } else {
            DVec3::ZERO
        };

        Air {
            wind: DVec3::new(wx, wy, thermal_w + slope_w) + gust + orages,
            thermal_w,
            slope_w,
            gust,
        }
    }

    /// Intégrale, de la hauteur de référence jusqu'à `agl`, du vent relatif à la dérive du thermique (m²/s). Divisée par
    /// la vitesse de montée de l'air, elle donne de combien l'axe s'écarte : l'air qui monte est emporté par le vent plus
    /// vite que la structure thermique ne se déplace. Cinématique du modèle, **non validée** contre des mesures.
    fn penche(&self, agl: f64) -> (f64, f64) {
        let zref = AXE_REF * self.cond.zi;
        let (ux, uy) = self.mean_wind(0.5 * self.cond.zi);
        let (dx, dy) = (DRIFT * ux, DRIFT * uy);
        let pas = (agl - zref) / AXE_PAS as f64;
        (0..AXE_PAS).fold((0.0, 0.0), |(x, y), i| {
            let (vx, vy) = self.mean_wind(zref + (i as f64 + 0.5) * pas);
            (x + (vx - dx) * pas, y + (vy - dy) * pas)
        })
    }

    /// Décalage (est, nord) en mètres de l'axe d'une ascendance d'intensité `force` à la hauteur `agl`, par rapport à son
    /// centre `(x, y)`. Nul par air calme.
    pub fn axe_thermique(&self, force: f64, agl: f64) -> (f64, f64) {
        decalage_axe(self.penche(agl), force, agl - AXE_REF * self.cond.zi)
    }

    /// Appelle `f` pour chaque thermique vivant à l'instant `t` dont le centre est dans le rectangle.
    ///
    /// Un thermique naît dans une cellule puis dérive : on cherche donc ses cellules de naissance en remontant le
    /// vent de la dérive maximale, pas seulement autour du rectangle (sinon les thermiques disparaîtraient en route).
    pub fn for_each_thermal(
        &self,
        (xmin, ymin, xmax, ymax): (f64, f64, f64, f64),
        t: f64,
        mut f: impl FnMut(&Thermal),
    ) {
        let c = &self.cond;
        if c.wstar <= 0.0 || c.trigger <= 0.0 {
            return;
        }
        let cell = 1.5 * c.zi;
        let (wx, wy) = self.mean_wind(0.5 * c.zi);
        let (dx, dy) = (DRIFT * wx * MAX_LIFE, DRIFT * wy * MAX_LIFE);
        // Les origines possibles sont le rectangle décalé de 0 à −dérive maximale.
        let (ox0, ox1) = (xmin - dx.max(0.0), xmax - dx.min(0.0));
        let (oy0, oy1) = (ymin - dy.max(0.0), ymax - dy.min(0.0));
        let (cx0, cx1) = (
            (ox0 / cell).floor() as i64 - 1,
            (ox1 / cell).floor() as i64 + 1,
        );
        let (cy0, cy1) = (
            (oy0 / cell).floor() as i64 - 1,
            (oy1 / cell).floor() as i64 + 1,
        );
        let wmag = (wx * wx + wy * wy).sqrt();
        let street_k = if wmag > 3.5 {
            ((wmag - 3.5) / 6.0).clamp(0.0, 0.52)
        } else {
            0.0
        };
        let (nx, ny) = if wmag > 1e-3 {
            (-wy / wmag, wx / wmag)
        } else {
            (0.0, 1.0)
        };
        let street_spacing = (2.4 * c.zi).max(1200.0);
        let slot_now = (t / SLOT).floor() as i64;
        let slots_back = (MAX_LIFE / SLOT).ceil() as i64;

        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                for slot in slot_now - slots_back..=slot_now {
                    let h = hash_cell(self.seed, cx, cy, slot);
                    let tire = unit(h);
                    // Sans occupation du sol, le facteur vaut 1 : tirage et force inchangés.
                    let plafond = PAQUET_MAX
                        * if self.surface.is_some() {
                            SURFACE_MAX
                        } else {
                            1.0
                        };
                    if tire > c.trigger * plafond {
                        continue;
                    }
                    let h2 = splitmix64(h);
                    let birth = (slot as f64 + unit(h2)) * SLOT;
                    let h3 = splitmix64(h2);
                    let life = 600.0 + (MAX_LIFE - 600.0) * unit(h3);
                    let age = t - birth;
                    if !(0.0..life).contains(&age) {
                        continue;
                    }
                    let h4 = splitmix64(h3);
                    let h5 = splitmix64(h4);
                    let mut ox = (cx as f64 + unit(h4)) * cell;
                    let mut oy = (cy as f64 + unit(h5)) * cell;
                    if street_k > 0.0 {
                        // Rues de nuages : alignement doux perpendiculaire au vent moyen.
                        let perp = ox * nx + oy * ny;
                        let target = (perp / street_spacing).round() * street_spacing;
                        let shift = (target - perp) * street_k;
                        ox += nx * shift;
                        oy += ny * shift;
                    }
                    let (px, py) = (ox + DRIFT * wx * age, oy + DRIFT * wy * age);
                    if px < xmin || px > xmax || py < ymin || py > ymax {
                        continue;
                    }
                    let source = self.surface.as_ref().map_or(1.0, |s| s.chauffe(ox, oy));
                    // Le paquet se lit dans la masse d'air (la naissance ramenée à l'instant 0), pas au sol.
                    let paquet = self.paquet(ox - wx * birth, oy - wy * birth);
                    if tire > c.trigger * source * paquet {
                        continue;
                    }
                    let a = age / life;
                    f(&Thermal {
                        id: h,
                        x: px,
                        y: py,
                        age,
                        life,
                        strength: c.wstar
                            * (0.7 + 0.8 * unit(splitmix64(h5)))
                            * (0.5 + 0.5 * source)
                            // Dans un paquet, l'air monte aussi un peu plus fort que dans une trouée.
                            * (0.75 + 0.25 * paquet),
                        envelope: 4.0 * a * (1.0 - a),
                    });
                }
            }
        }
    }

    /// Facteur à moyenne échelle sur le déclenchement au point `(x, y)` de la masse d'air : un bruit lisse, fort dans les
    /// paquets, faible dans les trouées.
    fn paquet(&self, x: f64, y: f64) -> f64 {
        let (u, v) = (x / PAQUET_M, y / PAQUET_M);
        let (i, j) = (u.floor() as i64, v.floor() as i64);
        let lisse = |t: f64| t * t * (3.0 - 2.0 * t);
        let (a, b) = (lisse(u - u.floor()), lisse(v - v.floor()));
        let coin = |di, dj| unit(hash_cell(self.seed ^ 0x9A0_0E75, i + di, j + dj, 0));
        let bas = coin(0, 0) + (coin(1, 0) - coin(0, 0)) * a;
        let haut = coin(0, 1) + (coin(1, 1) - coin(0, 1)) * a;
        // Contraste accru autour de la moyenne : des paquets nets, des trouées franches.
        let n = ((bas + (haut - bas) * b - 0.5) * 2.2 + 0.5).clamp(0.0, 1.0);
        PAQUET_MIN + (PAQUET_MAX - PAQUET_MIN) * n
    }

    /// Liste des thermiques vivants dans un rectangle (pour les nuages, les cartes de mise au point, l'aide au centrage).
    pub fn thermals_in(&self, rect: (f64, f64, f64, f64), t: f64) -> Vec<Thermal> {
        let mut v = Vec::new();
        self.for_each_thermal(rect, t, |th| v.push(*th));
        v
    }

    /// Nuages convectifs d'un rectangle : un cumulus par thermique assez mûr quand la couche dépasse le niveau de
    /// condensation, plus les cellules d'orage.
    pub fn cumulus_in(&self, rect: (f64, f64, f64, f64), t: f64) -> Vec<Cloud> {
        let c = &self.cond;
        let mut out = Vec::new();
        if c.zi <= c.lcl || self.colonnes.is_empty() {
            return out;
        }
        self.for_each_thermal(rect, t, |th| {
            if th.envelope <= 0.3 {
                return;
            }
            let f = ((th.strength / c.wstar.max(0.1) - 0.7) / 0.8).clamp(0.0, 1.0);
            let col = &self.colonnes[(f * (CLASSES - 1) as f64).round() as usize];
            // Le nuage monte à la vitesse de son air depuis que le thermique a atteint la base.
            let sommet = col.sommet_a(th.age - 0.08 * th.life);
            // Le couvercle borne la montée d'un petit thermique ; l'épaisseur varie avec sa vigueur du moment.
            // Un thermique isolé s'arrête au congestus : les tours plus hautes sont les cellules d'orage (`orage.rs`),
            // qui rassemblent plusieurs thermiques et font redescendre l'air autour d'elles.
            let epaisseur =
                ((sommet - col.base()) * (0.4 + 0.6 * th.envelope)).clamp(60.0, 3_000.0);
            // Dans un champ de cumulus il y a beaucoup de petits nuages et quelques gros (Neggers et al., « Size statistics
            // of cumulus cloud populations in large-eddy simulations », J. Atmos. Sci., 2003). Le tirage vient de
            // l'identité du thermique ; les bornes sont réglées à l'œil.
            let u =
                ((th.id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f64) / ((1u64 << 24) as f64);
            let taille = 0.55 + 1.35 * u * u * u;
            let epaisseur = (epaisseur * taille.powf(0.6)).clamp(60.0, 3_000.0);
            let large = 1.6 * th.envelope.sqrt() * taille;
            let rayon = col.a(col.base() + 0.4 * epaisseur).rayon * large;
            let (ax, ay) = self.axe_thermique(th.strength, col.base());
            let mut n = Cloud::depuis(
                th.id,
                (th.x + ax, th.y + ay),
                col.base(),
                epaisseur,
                rayon,
                col,
                large,
            );
            n.vie = ((1.0 - th.age / th.life) / 0.3).clamp(0.0, 1.0);
            out.push(n);
        });
        self.nuages_d_orage(rect, t, &mut out);
        out
    }

    /// Thermiques actifs dans un rectangle, pour l'affichage. La montée au centre est celle du modèle (`thermal_w`) : cœur
    /// gaussien moins anneau de compensation (coefficient 0,75 au centre), profil d'Allen maximal à `s ≈ 0,4`.
    pub fn thermal_views_in(&self, rect: (f64, f64, f64, f64), t: f64) -> Vec<ThermalView> {
        let c = &self.cond;
        let cloud = (c.zi > c.lcl).then_some(c.lcl);
        let mut out = Vec::new();
        self.for_each_thermal(rect, t, |th| {
            if th.x < rect.0 || th.x > rect.2 || th.y < rect.1 || th.y > rect.3 {
                return;
            }
            let prof = allen_profile(0.4);
            out.push(ThermalView {
                force: th.strength,
                id: th.id,
                x: th.x,
                y: th.y,
                core_w: th.strength * 1.3 * th.envelope * prof * 0.75,
                radius_mid: allen_radius(0.5, c.zi),
                top_agl: c.zi,
                cloud_base_agl: cloud,
            });
        });
        out
    }

    fn thermal_w(&self, x: f64, y: f64, agl: f64, t: f64) -> f64 {
        let c = &self.cond;
        if c.wstar <= 0.0 || c.trigger <= 0.0 || agl <= 0.0 || agl >= 1.1 * c.zi {
            return 0.0;
        }
        let s = agl / c.zi;
        let prof = allen_profile(s);
        if prof <= 0.0 {
            return 0.0;
        }
        let r = allen_radius(s, c.zi);
        // Avec du vent l'axe penche : à cette hauteur il n'est plus à l'aplomb du centre du thermique.
        let p = self.penche(agl);
        let ecart = agl - AXE_REF * c.zi;
        // L'anneau de compensation s'étend à 2r ; au-delà de 5r la contribution est négligeable.
        let reach = 5.0 * r + libm::hypot(p.0, p.1).min(ecart.abs());
        let mut w = 0.0;
        self.for_each_thermal((x - reach, y - reach, x + reach, y + reach), t, |th| {
            let (ax, ay) = decalage_axe(p, th.strength, ecart);
            let (cx, cy) = (th.x + ax, th.y + ay);
            let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
            let q = d2 / (r * r);
            // Cœur gaussien moins anneau de compensation (intégrale nulle : coefficient 1/k² pour k = 2).
            let shape = libm::exp(-q) - 0.25 * libm::exp(-q / 4.0);
            w += th.strength * 1.3 * th.envelope * prof * shape;
        });
        w
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn thermals_in_donne_des_ascendances_dans_le_rectangle() {
        let a = Atmosphere::new(7, Conditions::belle_journee());
        let rect = (-8_000.0, -8_000.0, 8_000.0, 8_000.0);
        let v = a.thermal_views_in(rect, 3.0 * 3600.0);
        assert!(!v.is_empty(), "une belle journée a des thermiques");
        for th in &v {
            assert!(th.x >= rect.0 && th.x <= rect.2 && th.y >= rect.1 && th.y <= rect.3);
            assert!(th.core_w >= 0.0 && th.core_w < 12.0, "{}", th.core_w);
            assert!(th.radius_mid >= 10.0 && th.top_agl > 0.0);
        }
        // Identités uniques et résultat identique d'un appel à l'autre.
        let mut ids: Vec<u64> = v.iter().map(|t| t.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), v.len());
        assert_eq!(v, a.thermal_views_in(rect, 3.0 * 3600.0));
        // Air calme : aucun thermique.
        let calme = Atmosphere::new(
            7,
            Conditions {
                wstar: 0.0,
                ..Conditions::belle_journee()
            },
        );
        assert!(calme.thermal_views_in(rect, 3.0 * 3600.0).is_empty());
    }

    use super::*;

    struct Plat;
    impl Ground for Plat {
        fn height(&self, _x: f64, _y: f64) -> f64 {
            0.0
        }
    }

    #[test]
    fn avec_du_vent_l_ascendance_penche_sous_le_vent() {
        let mut cond = Conditions::belle_journee();
        cond.wind = (8.0, 0.0);
        let atm = Atmosphere::new(11, cond);
        let haut = 0.8 * atm.cond.zi;
        let (dx, dy) = atm.axe_thermique(2.5, haut);
        assert!(dx > 100.0, "sous le vent en haut : {dx}");
        assert!(dy.abs() < 1e-9);
        assert!(
            atm.axe_thermique(2.5, 20.0).0 < 0.0,
            "la source est au vent"
        );
        // Plus l'ascendance est forte, plus elle reste droite.
        assert!(atm.axe_thermique(4.0, haut).0 < dx);
        // La physique suit l'axe : en haut, on monte mieux sur l'axe penché qu'à l'aplomb du centre.
        let t = 3_600.0;
        let vues = atm.thermal_views_in((-6_000.0, -6_000.0, 6_000.0, 6_000.0), t);
        let v = vues
            .iter()
            .max_by(|a, b| a.core_w.total_cmp(&b.core_w))
            .unwrap();
        let (ax, _) = atm.axe_thermique(v.force, haut);
        let w = |x: f64| atm.air(DVec3::new(x, v.y, haut), t, &Plat).thermal_w;
        assert!(w(v.x + ax) > w(v.x), "{} contre {}", w(v.x + ax), w(v.x));
    }

    #[test]
    fn sans_vent_l_axe_reste_vertical() {
        let atm = Atmosphere::new(
            11,
            Conditions {
                wind: (0.0, 0.0),
                ..Conditions::belle_journee()
            },
        );
        assert_eq!(atm.axe_thermique(2.0, 900.0), (0.0, 0.0));
    }

    #[test]
    fn profil_vertical_normalise() {
        let max = (1..1000)
            .map(|i| allen_profile(i as f64 / 1000.0))
            .fold(0.0, f64::max);
        assert!((max - 1.0).abs() < 0.01, "max={max}");
        assert_eq!(allen_profile(0.0), 0.0);
        assert_eq!(allen_profile(1.2), 0.0);
    }

    #[test]
    fn sans_etat_meme_reponse_dans_tout_ordre() {
        let atm = Atmosphere::new(5, Conditions::belle_journee());
        let pts: Vec<(DVec3, f64)> = (0..200)
            .map(|i| {
                (
                    DVec3::new(
                        i as f64 * 311.0 % 20_000.0,
                        i as f64 * 197.0 % 20_000.0,
                        600.0 + i as f64,
                    ),
                    900.0 + i as f64 * 13.0,
                )
            })
            .collect();
        let a: Vec<Air> = pts.iter().map(|&(p, t)| atm.air(p, t, &Plat)).collect();
        let b: Vec<Air> = pts
            .iter()
            .rev()
            .map(|&(p, t)| atm.air(p, t, &Plat))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        assert_eq!(a, b);
    }

    #[test]
    fn air_calme_sans_ascendance() {
        let atm = Atmosphere::new(5, Conditions::air_calme());
        let air = atm.air(DVec3::new(100.0, 100.0, 800.0), 1000.0, &Plat);
        assert_eq!(air.wind, DVec3::ZERO);
    }

    #[test]
    fn il_existe_des_ascendances_et_des_descendances_plausibles() {
        let atm = Atmosphere::new(11, Conditions::belle_journee());
        let (mut wmax, mut wmin, mut montants) = (f64::MIN, f64::MAX, 0usize);
        let n = 60_000;
        for i in 0..n {
            let p = DVec3::new((i % 300) as f64 * 100.0, (i / 300) as f64 * 100.0, 700.0);
            let w = atm.air(p, 3_600.0, &Plat).thermal_w;
            wmax = wmax.max(w);
            wmin = wmin.min(w);
            if w > 0.5 {
                montants += 1;
            }
        }
        // Hypothèses de ce premier jet : cœur de 1 à 4 m/s, descendances faibles, ascendances rares (< 20 % de la surface).
        assert!((1.0..5.0).contains(&wmax), "wmax={wmax}");
        assert!(wmin > -1.5, "wmin={wmin}");
        let part = montants as f64 / n as f64;
        assert!((0.005..0.20).contains(&part), "part montante={part}");
    }

    #[test]
    fn ascendance_nulle_hors_couche() {
        let atm = Atmosphere::new(11, Conditions::belle_journee());
        assert_eq!(atm.thermal_w(0.0, 0.0, 2_500.0, 3_600.0), 0.0);
        assert_eq!(atm.thermal_w(0.0, 0.0, -5.0, 3_600.0), 0.0);
    }

    #[test]
    fn pente_au_vent_monte_sous_le_vent_descend() {
        struct Crete;
        impl Ground for Crete {
            // Pente de 20 % montant vers l'est.
            fn height(&self, x: f64, _y: f64) -> f64 {
                0.2 * x
            }
        }
        let atm = Atmosphere::new(
            1,
            Conditions {
                wstar: 0.0,
                trigger: 0.0,
                wind: (8.0, 0.0),
                ..Conditions::air_calme()
            },
        );
        let p = DVec3::new(1_000.0, 0.0, 0.2 * 1_000.0 + 80.0);
        let au_vent = atm.air(p, 0.0, &Crete);
        assert!(au_vent.slope_w > 0.5, "{}", au_vent.slope_w);
        struct Dos;
        impl Ground for Dos {
            fn height(&self, x: f64, _y: f64) -> f64 {
                -0.2 * x
            }
        }
        let sous_le_vent = atm.air(DVec3::new(1_000.0, 0.0, -200.0 + 80.0), 0.0, &Dos);
        assert!(sous_le_vent.slope_w < -0.5);
    }

    #[test]
    fn l_eau_eteint_les_thermiques_et_le_village_les_nourrit() {
        #[derive(Debug)]
        struct Uniforme(f64);
        impl Surface for Uniforme {
            fn chauffe(&self, _: f64, _: f64) -> f64 {
                self.0
            }
        }
        let rect = (-20_000.0, -20_000.0, 20_000.0, 20_000.0);
        let mut atmo = Atmosphere::new(7, Conditions::belle_journee());
        let compte = |a: &Atmosphere| {
            let v = a.thermals_in(rect, 3_000.0);
            let force = v.iter().map(|t| t.strength).sum::<f64>() / v.len().max(1) as f64;
            (v.len(), force)
        };
        let sans = compte(&atmo);
        atmo.surface = Some(Arc::new(Uniforme(1.0)));
        assert_eq!(compte(&atmo), sans, "un champ ordinaire ne change rien");
        atmo.surface = Some(Arc::new(Uniforme(0.1)));
        let eau = compte(&atmo);
        atmo.surface = Some(Arc::new(Uniforme(1.3)));
        let village = compte(&atmo);
        assert!(eau.0 * 4 < sans.0 && eau.1 < sans.1, "{eau:?} {sans:?}");
        assert!(
            village.0 > sans.0 && village.1 > sans.1,
            "{village:?} {sans:?}"
        );
    }

    #[test]
    fn un_thermique_n_est_jamais_perdu_en_derivant() {
        // Régression : la première version ne cherchait que les cellules voisines du point, et perdait un thermique
        // dès qu'il avait dérivé de plus d'une cellule. On suit un thermique de sa naissance à sa mort.
        let atm = Atmosphere::new(3, Conditions::belle_journee());
        let t0 = 7_200.0;
        let vus = atm.thermals_in((-50_000.0, -50_000.0, 50_000.0, 50_000.0), t0);
        assert!(vus.len() > 20, "{} thermiques", vus.len());
        let ref_th = vus
            .iter()
            .find(|th| th.age > 100.0 && th.life - th.age > 500.0)
            .copied()
            .expect("un thermique en cours");
        // 400 s plus tard, il doit toujours être là, déplacé par le vent (à 0,8 × le vent moyen de la couche).
        let (wx, wy) = atm.mean_wind(0.5 * atm.cond.zi);
        let (ex, ey) = (ref_th.x + DRIFT * wx * 400.0, ref_th.y + DRIFT * wy * 400.0);
        let plus_tard = atm.thermals_in((ex - 1.0, ey - 1.0, ex + 1.0, ey + 1.0), t0 + 400.0);
        assert_eq!(plus_tard.len(), 1, "le thermique a disparu en dérivant");
        assert!((plus_tard[0].age - ref_th.age - 400.0).abs() < 1e-6);
    }

    #[test]
    fn la_liste_et_le_champ_sont_coherents() {
        // Au centre d'un thermique mûr, l'ascendance est franchement positive.
        let atm = Atmosphere::new(9, Conditions::belle_journee());
        let t = 9_000.0;
        let ths = atm.thermals_in((-30_000.0, -30_000.0, 30_000.0, 30_000.0), t);
        let mur = ths
            .iter()
            .filter(|th| th.envelope > 0.9)
            .copied()
            .next()
            .expect("un thermique mûr");
        let w = atm.thermal_w(mur.x, mur.y, 0.25 * atm.cond.zi, t);
        assert!(w > 0.8, "w au cœur = {w}");
    }

    #[test]
    fn les_cumulus_viennent_en_paquets_avec_des_trouees() {
        let atm = Atmosphere::new(7, Conditions::belle_journee());
        // Nombre de thermiques par carré de 7 km sur 112 km de côté.
        let mut n = Vec::new();
        for j in -8..8 {
            for i in -8..8 {
                let (x, y) = (f64::from(i) * 7_000.0, f64::from(j) * 7_000.0);
                n.push(
                    atm.thermals_in((x, y, x + 7_000.0, y + 7_000.0), 9_000.0)
                        .len() as f64,
                );
            }
        }
        let moyenne = n.iter().sum::<f64>() / n.len() as f64;
        let variance = n.iter().map(|v| (v - moyenne).powi(2)).sum::<f64>() / n.len() as f64;
        // Des tirages indépendants par maille donnent une variance inférieure à la moyenne (mesuré : 0,5 fois).
        assert!(variance > 1.5 * moyenne, "{moyenne} {variance}");
    }

    #[test]
    fn cumulus_seulement_au_dessus_du_niveau_de_condensation() {
        let rect = (-30_000.0, -30_000.0, 30_000.0, 30_000.0);
        let belle = Atmosphere::new(9, Conditions::belle_journee());
        let nuages = belle.cumulus_in(rect, 9_000.0);
        assert!(!nuages.is_empty());
        assert!(
            nuages
                .iter()
                .all(|c| c.base_agl == 1_700.0 && c.thickness > 0.0 && c.radius > 0.0)
        );
        // Ciel bleu : couche sèche, aucun cumulus.
        let bleu = Atmosphere::new(
            9,
            Conditions {
                lcl: 3_000.0,
                ..Conditions::belle_journee()
            },
        );
        assert!(bleu.cumulus_in(rect, 9_000.0).is_empty());
    }

    #[test]
    fn l_identite_d_un_nuage_est_stable_et_unique() {
        let atm = Atmosphere::new(9, Conditions::belle_journee());
        let rect = (-30_000.0, -30_000.0, 30_000.0, 30_000.0);
        let a = atm.cumulus_in(rect, 9_000.0);
        let b = atm.cumulus_in(rect, 9_030.0);
        // Pas deux nuages de même identité à un instant donné.
        let mut ids: Vec<u64> = a.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), a.len());
        // Trente secondes plus tard, la plupart des nuages sont les mêmes (ils dérivent, ils ne sont pas retirés).
        let communs = b.iter().filter(|c| a.iter().any(|d| d.id == c.id)).count();
        assert!(
            communs * 10 >= a.len() * 8,
            "{communs} nuages communs sur {}",
            a.len()
        );
        // Et un nuage qui persiste s'est déplacé avec le vent, pas téléporté.
        let (x0, y0) = a
            .iter()
            .find(|c| b.iter().any(|d| d.id == c.id))
            .map(|c| (c.x, c.y))
            .unwrap();
        let id = a.iter().find(|c| (c.x, c.y) == (x0, y0)).unwrap().id;
        let d = b.iter().find(|c| c.id == id).unwrap();
        assert!(
            ((d.x - x0).powi(2) + (d.y - y0).powi(2)).sqrt() < 200.0,
            "dérive en 30 s : {} m",
            ((d.x - x0).powi(2) + (d.y - y0).powi(2)).sqrt()
        );
    }
}
