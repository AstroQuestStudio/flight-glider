//! Réglages graphiques : préréglages de qualité (léger, moyen, élevé, ultra), anticrénelage (FXAA, SMAA, MSAA, TAA), netteté
//! adaptative (CAS), distances d'affichage et force du détail du sol. Appliqués à la caméra principale et aux ressources du
//! rendu à chaque changement ; sauvegardés dans `config/graphismes.txt`.
//!
//! Les arêtes qui oscillent (bâtiments, câble, ailes) sont du crénelage : SMAA (peu coûteux, bon sur carte intégrée) en
//! réduit l'essentiel ; TAA (temporel) supprime aussi le scintillement en mouvement, mais impose un prépasse de profondeur
//! et de vecteurs de mouvement (coûteux sur une carte intégrée : voir `docs/PLAN-ULTIME.md`). DLSS : voir `dlss_note`.

use bevy::{
    anti_alias::{
        contrast_adaptive_sharpening::ContrastAdaptiveSharpening,
        fxaa::Fxaa,
        smaa::{Smaa, SmaaPreset},
        taa::TemporalAntiAliasing,
    },
    core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass},
    prelude::*,
    render::camera::{MipBias, TemporalJitter},
};

use crate::{
    RenderOrigin, bati_view::BatiData, foret_view::TreesData, ground_detail::GroundMaterial,
    scene::MainCamera,
};

/// Fichier de réglages (relatif au dossier de lancement).
pub const CONFIG_FILE: &str = "config/graphismes.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AaMode {
    Off,
    Fxaa,
    SmaaMedium,
    SmaaHigh,
    Msaa4,
    Taa,
}

impl AaMode {
    pub const ALL: [AaMode; 6] = [
        AaMode::Off,
        AaMode::Fxaa,
        AaMode::SmaaMedium,
        AaMode::SmaaHigh,
        AaMode::Msaa4,
        AaMode::Taa,
    ];

    /// Nom court (ligne de commande, fichier de réglages) : sans accent.
    pub fn name(self) -> &'static str {
        match self {
            AaMode::Off => "aucun",
            AaMode::Fxaa => "fxaa",
            AaMode::SmaaMedium => "smaa-moyen",
            AaMode::SmaaHigh => "smaa-haut",
            AaMode::Msaa4 => "msaa4",
            AaMode::Taa => "taa",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == s.trim())
    }

    /// Libellé affiché dans l'interface (avec accents).
    pub fn display(self) -> &'static str {
        match self {
            AaMode::Off => "aucun",
            AaMode::Fxaa => "FXAA",
            AaMode::SmaaMedium => "SMAA moyen",
            AaMode::SmaaHigh => "SMAA élevé",
            AaMode::Msaa4 => "MSAA ×4",
            AaMode::Taa => "TAA",
        }
    }

    /// Mode suivant dans le cycle (touche de réglage).
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Light,
    Medium,
    High,
    Ultra,
}

impl Quality {
    pub const ALL: [Quality; 4] = [
        Quality::Light,
        Quality::Medium,
        Quality::High,
        Quality::Ultra,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Quality::Light => "leger",
            Quality::Medium => "moyen",
            Quality::High => "eleve",
            Quality::Ultra => "ultra",
        }
    }

    /// Libellé affiché dans l'interface (avec accents).
    pub fn display(self) -> &'static str {
        match self {
            Quality::Light => "léger",
            Quality::Medium => "moyen",
            Quality::High => "élevé",
            Quality::Ultra => "ultra",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let t = s.trim().to_lowercase().replace(['é', 'è'], "e");
        match t.as_str() {
            "leger" | "light" => Some(Quality::Light),
            "moyen" | "medium" => Some(Quality::Medium),
            "eleve" | "high" => Some(Quality::High),
            "ultra" => Some(Quality::Ultra),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|q| *q == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

/// Réglages graphiques courants.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct GfxSettings {
    pub quality: Quality,
    pub aa: AaMode,
    /// Netteté adaptative (CAS) après l'anticrénelage.
    pub sharpen: bool,
    /// Force du détail fin du sol (0 = coupé).
    pub micro: f32,
    /// Rayon (m) d'affichage des arbres et des bâtiments.
    pub tree_radius: f64,
    pub building_radius: f64,
    /// Nuages volumétriques (cumulus à bourgeons, éclairage et diffusion) plutôt que les nuages simples ; pris en compte au
    /// lancement d'un vol (+ 0,1 ms mesuré à 720p, dev).
    pub volumetric_clouds: bool,
}

impl GfxSettings {
    /// Préréglage de qualité. « Moyen » reproduit l'aspect par défaut d'avant les réglages, avec SMAA en plus.
    pub fn preset(q: Quality) -> Self {
        match q {
            Quality::Light => Self {
                quality: q,
                aa: AaMode::SmaaMedium,
                sharpen: false,
                // Léger : pas de détail fin du sol (≈ 1 ms de GPU à 720p sur Iris Xe, mesuré).
                micro: 0.0,
                tree_radius: 600.0,
                building_radius: 3_000.0,
                volumetric_clouds: false,
            },
            Quality::Medium => Self {
                quality: q,
                aa: AaMode::SmaaHigh,
                sharpen: false,
                micro: 1.5,
                tree_radius: 1_000.0,
                building_radius: 4_500.0,
                volumetric_clouds: false,
            },
            Quality::High => Self {
                quality: q,
                aa: AaMode::Taa,
                sharpen: true,
                micro: 2.5,
                tree_radius: 2_500.0,
                building_radius: 6_000.0,
                volumetric_clouds: false,
            },
            Quality::Ultra => Self {
                quality: q,
                aa: AaMode::Taa,
                sharpen: true,
                micro: 3.0,
                tree_radius: 5_000.0,
                building_radius: 9_000.0,
                volumetric_clouds: false,
            },
        }
    }

    /// Préréglage choisi d'après la carte graphique : intégrée → moyen, dédiée → élevé.
    pub fn auto(integrated: bool) -> Self {
        Self::preset(if integrated {
            Quality::Medium
        } else {
            Quality::High
        })
    }

    /// Lit un fichier de réglages (`clé=valeur`, `#` commentaire). Les clés inconnues et les valeurs illisibles sont
    /// ignorées (on garde `base`) ; rien n'est deviné.
    pub fn from_text(text: &str, base: Self) -> Self {
        let mut s = base;
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                // Le préréglage remplace tout ; les clés suivantes le précisent.
                "qualite" => {
                    if let Some(q) = Quality::parse(v) {
                        s = Self::preset(q);
                    }
                }
                "anticrenelage" => {
                    if let Some(a) = AaMode::parse(v) {
                        s.aa = a;
                    }
                }
                "nettete" => s.sharpen = matches!(v, "oui" | "1" | "vrai"),
                "detail-sol" => {
                    if let Ok(x) = v.replace(',', ".").parse::<f32>()
                        && x.is_finite()
                    {
                        s.micro = x.clamp(0.0, 8.0);
                    }
                }
                "rayon-arbres" => {
                    if let Ok(x) = v.parse::<f64>()
                        && x.is_finite()
                    {
                        s.tree_radius = x.clamp(0.0, 12_000.0);
                    }
                }
                "nuages-volumetriques" => s.volumetric_clouds = matches!(v, "oui" | "1" | "vrai"),
                "rayon-batiments" => {
                    if let Ok(x) = v.parse::<f64>()
                        && x.is_finite()
                    {
                        s.building_radius = x.clamp(0.0, 20_000.0);
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        format!(
            "# Réglages graphiques (écrits par le simulateur ; modifiables à la main).\nqualite={}\nanticrenelage={}\nnettete={}\ndetail-sol={}\nrayon-arbres={}\nrayon-batiments={}\nnuages-volumetriques={}\n",
            self.quality.name(),
            self.aa.name(),
            if self.sharpen { "oui" } else { "non" },
            self.micro,
            self.tree_radius,
            self.building_radius,
            if self.volumetric_clouds { "oui" } else { "non" },
        )
    }

    /// Lit `config/graphismes.txt` s'il existe.
    pub fn load(base: Self) -> Self {
        match crate::donnees_joueur::config_read(CONFIG_FILE) {
            Ok(t) => Self::from_text(&t, base),
            Err(_) => base,
        }
    }

    pub fn first_launch(adapter: Option<&bevy::render::renderer::RenderAdapterInfo>) -> Self {
        let base = Self::preset(Quality::Medium);
        match crate::donnees_joueur::config_read(CONFIG_FILE) {
            Ok(text) => return Self::from_text(&text, base),
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => return base,
            Err(_) => {}
        }
        let Some(adapter) = adapter else { return base };
        let quality = if adapter.device_type == wgpu_types::DeviceType::DiscreteGpu {
            Quality::High
        } else {
            Quality::Medium
        };
        eprintln!(
            "GPU {} ({:?}) · préréglage {}",
            adapter.name,
            adapter.device_type,
            quality.name()
        );
        let settings = Self::preset(quality);
        settings.save();
        settings
    }

    pub fn save(&self) {
        if let Err(e) = crate::donnees_joueur::config_write(CONFIG_FILE, &self.to_text()) {
            eprintln!("Enregistrement des graphismes : {e}");
        }
    }

    /// Libellé court pour le HUD.
    pub fn label(&self) -> String {
        format!(
            "qualite {}, anticrenelage {}{}",
            self.quality.name(),
            self.aa.name(),
            if self.sharpen { " + nettete" } else { "" }
        )
    }
}

/// Note sur DLSS : le support DLSS de Bevy (`bevy/dlss`) exige le kit NVIDIA (variable `DLSS_SDK`), une carte RTX et Vulkan ;
/// il n'est pas compilé par défaut. Il n'a pas été essayé ici (le portable de développement est une Intel Iris Xe).
pub fn dlss_note() -> &'static str {
    "DLSS : non compilé par défaut (kit NVIDIA et carte RTX requis), jamais essayé sur la machine de développement"
}

/// Vrai tant que les réglages doivent être choisis d'après la carte graphique (ni fichier, ni option de qualité).
#[derive(Resource)]
pub struct GfxAuto(pub bool);

/// Choisit le préréglage selon la carte graphique (intégrée : moyen ; dédiée : élevé) quand rien n'a été demandé, et note la
/// carte détectée. Le fabricant (NVIDIA : 0x10DE) servira à ouvrir des réglages propres à une carte.
pub fn auto_detect(
    mut auto: ResMut<GfxAuto>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    mut settings: ResMut<GfxSettings>,
) {
    if !auto.0 {
        return;
    }
    let Some(info) = adapter else { return };
    auto.0 = false;
    let integrated = format!("{:?}", info.device_type) == "IntegratedGpu";
    eprintln!(
        "carte graphique : {} (fabricant {:#06x}, {:?}) → préréglage {}",
        info.name,
        info.vendor,
        info.device_type,
        if integrated { "moyen" } else { "élevé" }
    );
    // Fabricant NVIDIA : DLSS serait possible (kit et fonction Cargo requis) ; on le dit une fois.
    if info.vendor == 0x10DE {
        eprintln!("{}", dlss_note());
    }
    *settings = GfxSettings::auto(integrated);
}

/// Applique les réglages à la caméra principale et aux ressources de rendu quand ils changent.
pub fn apply_settings(
    args: Res<crate::Args>,
    mut commands: Commands,
    settings: Res<GfxSettings>,
    cam: Query<Entity, Or<(With<MainCamera>, With<crate::views::ViewCamera>)>>,
    mut suns: Query<&mut DirectionalLight, With<crate::sky::SunLight>>,
    mut trees: ResMut<TreesData>,
    mut bati: ResMut<BatiData>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    if !settings.is_changed() {
        return;
    }
    let _prof = crate::prof::scope("gfx::apply_settings");
    let shadows_on = !args.no_shadows && matches!(settings.quality, Quality::High | Quality::Ultra);
    for mut sun in &mut suns {
        sun.shadow_maps_enabled = shadows_on;
    }
    let shadow_size = if matches!(settings.quality, Quality::High | Quality::Ultra) {
        2048
    } else {
        1024
    };
    commands.insert_resource(bevy::light::DirectionalLightShadowMap { size: shadow_size });
    trees.radius = settings.tree_radius;
    bati.radius = settings.building_radius;
    let ids: Vec<_> = materials.ids().collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.tune.x = settings.micro;
        }
    }
    // Caméra principale et vues supplémentaires (multi-projecteurs) : mêmes réglages d'anticrénelage.
    for e in &cam {
        apply_to_camera(&mut commands, e, &settings);
    }
}

fn apply_to_camera(commands: &mut Commands, e: Entity, settings: &GfxSettings) {
    let mut cam = commands.entity(e);
    // On retire tout l'anticrénelage (et les composants que TAA impose : prépasses, gigue, biais de mip), puis on remet le
    // mode choisi : un prépasse inutile coûterait cher sur une carte intégrée.
    cam.remove::<(
        Fxaa,
        Smaa,
        TemporalAntiAliasing,
        ContrastAdaptiveSharpening,
        TemporalJitter,
        MipBias,
        DepthPrepass,
        MotionVectorPrepass,
    )>();
    match settings.aa {
        AaMode::Off => {
            cam.insert(Msaa::Off);
        }
        AaMode::Fxaa => {
            cam.insert((Msaa::Off, Fxaa::default()));
        }
        AaMode::SmaaMedium => {
            cam.insert((
                Msaa::Off,
                Smaa {
                    preset: SmaaPreset::Medium,
                },
            ));
        }
        AaMode::SmaaHigh => {
            cam.insert((
                Msaa::Off,
                Smaa {
                    preset: SmaaPreset::High,
                },
            ));
        }
        AaMode::Msaa4 => {
            cam.insert(Msaa::Sample4);
        }
        AaMode::Taa => {
            cam.insert((Msaa::Off, TemporalAntiAliasing::default(), MipBias(-0.5)));
        }
    }
    if settings.sharpen {
        cam.insert(ContrastAdaptiveSharpening {
            enabled: true,
            sharpening_strength: 0.5,
            denoise: false,
        });
    }
}

/// Touches : F5 change le préréglage de qualité, F6 le mode d'anticrénelage, F7 la netteté. Sauvegarde à chaque changement.
pub fn hotkeys(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<GfxSettings>) {
    let mut s = settings.clone();
    if keys.just_pressed(KeyCode::F5) {
        s = Self_preset(s.quality.next());
    }
    if keys.just_pressed(KeyCode::F6) {
        s.aa = s.aa.next();
    }
    if keys.just_pressed(KeyCode::F7) {
        s.sharpen = !s.sharpen;
    }
    if s != *settings {
        s.save();
        eprintln!("réglages graphiques : {}", s.label());
        *settings = s;
    }
}

#[allow(non_snake_case)]
fn Self_preset(q: Quality) -> GfxSettings {
    GfxSettings::preset(q)
}

/// Quand le rendu est recentré (tous les 6 km), les vecteurs de mouvement sautent une image : on remet l'historique de TAA à
/// zéro pour éviter une traînée.
pub fn taa_reset_on_recenter(origin: Res<RenderOrigin>, mut q: Query<&mut TemporalAntiAliasing>) {
    if origin.is_changed() {
        for mut t in &mut q {
            t.reset = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_nuages_volumetriques_suivent_la_qualite_et_le_fichier() {
        // Les imposteurs sont le défaut partout ; le lancer de rayons reste un choix explicite, gardé dans le fichier.
        for q in [
            Quality::Light,
            Quality::Medium,
            Quality::High,
            Quality::Ultra,
        ] {
            assert!(!GfxSettings::preset(q).volumetric_clouds);
        }
        let mut s = GfxSettings::preset(Quality::High);
        s.volumetric_clouds = false;
        let r = GfxSettings::from_text(&s.to_text(), GfxSettings::preset(Quality::Light));
        assert!(!r.volumetric_clouds && r.quality == Quality::High);
        let r = GfxSettings::from_text(
            "nuages-volumetriques=oui
",
            GfxSettings::preset(Quality::Light),
        );
        assert!(r.volumetric_clouds);
    }

    #[test]
    fn les_noms_des_modes_se_relisent_et_le_cycle_boucle() {
        for m in AaMode::ALL {
            assert_eq!(AaMode::parse(m.name()), Some(m));
        }
        let mut m = AaMode::Off;
        for _ in 0..AaMode::ALL.len() {
            m = m.next();
        }
        assert_eq!(m, AaMode::Off);
        assert_eq!(AaMode::parse("inconnu"), None);
    }

    #[test]
    fn les_qualites_se_lisent_avec_ou_sans_accent_et_en_anglais() {
        assert_eq!(Quality::parse("léger"), Some(Quality::Light));
        assert_eq!(Quality::parse("ÉLEVÉ"), Some(Quality::High));
        assert_eq!(Quality::parse("ultra"), Some(Quality::Ultra));
        assert_eq!(Quality::parse("medium"), Some(Quality::Medium));
        assert_eq!(Quality::parse("x"), None);
        assert_eq!(Quality::Ultra.next(), Quality::Light);
    }

    #[test]
    fn les_prereglages_montent_en_qualite() {
        let p: Vec<GfxSettings> = Quality::ALL.into_iter().map(GfxSettings::preset).collect();
        for w in p.windows(2) {
            assert!(w[1].tree_radius >= w[0].tree_radius);
            assert!(w[1].building_radius >= w[0].building_radius);
            assert!(w[1].micro >= w[0].micro);
        }
        // Léger : pas de prépasse (SMAA) ; élevé et ultra : TAA.
        assert!(matches!(p[0].aa, AaMode::SmaaMedium));
        assert_eq!(p[2].aa, AaMode::Taa);
        assert_eq!(p[3].aa, AaMode::Taa);
    }

    #[test]
    fn auto_choisit_selon_la_carte() {
        assert_eq!(GfxSettings::auto(true).quality, Quality::Medium);
        assert_eq!(GfxSettings::auto(false).quality, Quality::High);
    }

    #[test]
    fn le_fichier_fait_l_aller_retour() {
        for q in Quality::ALL {
            let mut s = GfxSettings::preset(q);
            s.aa = AaMode::Fxaa;
            s.sharpen = !s.sharpen;
            s.micro = 1.5;
            let t = s.to_text();
            let r = GfxSettings::from_text(&t, GfxSettings::preset(Quality::Light));
            // `qualite` est relu avant les autres clés : le résultat est identique.
            assert_eq!(r.aa, s.aa);
            assert_eq!(r.sharpen, s.sharpen);
            assert!((r.micro - 1.5).abs() < 1e-6);
            assert_eq!(r.quality, q);
            assert_eq!(r.tree_radius, s.tree_radius);
        }
    }

    #[test]
    fn un_fichier_abime_ne_change_rien_et_ne_panique_pas() {
        let base = GfxSettings::preset(Quality::Medium);
        for t in [
            "",
            "n'importe quoi",
            "qualite=???\nanticrenelage=zzz\ndetail-sol=NaN\nrayon-arbres=inf",
            "detail-sol=1e99\nrayon-arbres=-5",
        ] {
            let r = GfxSettings::from_text(t, base.clone());
            assert!(
                r.micro.is_finite() && (0.0..=8.0).contains(&r.micro),
                "{t:?}"
            );
            assert!(r.tree_radius >= 0.0 && r.tree_radius.is_finite());
        }
        assert_eq!(GfxSettings::from_text("", base.clone()), base);
    }

    #[test]
    fn ng28_budget_adaptatif_hysteresis_sans_oscillation() {
        let mut b = AdaptiveBudget::enabled(60.0);
        // Pas d'oscillation sur un seul pic isolé.
        b.sample_frame(28.0);
        assert_eq!(b.tier, 0);
        // Surcharge soutenue -> monte de palier de réduction.
        for _ in 0..30 {
            b.sample_frame(25.0);
        }
        assert!(b.tier >= 1);
        let scaled_tree = b.scaled_tree_radius(2500.0);
        assert!((800.0..2500.0).contains(&scaled_tree));
        // Reprise stable -> redescend de palier après hystérésis longue.
        for _ in 0..100 {
            b.sample_frame(10.0);
        }
        assert_eq!(b.tier, 0);
    }
}

/// Contrôleur de budget adaptatif avec hystérésis pour tenir la cible FPS sans toucher la physique ni le HUD (NG-28).
#[derive(Resource, Clone, Copy, Debug)]
pub struct AdaptiveBudget {
    pub active: bool,
    pub target_ms: f32,
    /// 0 = plein détail, 1 = léger allègement rayons, 2 = ombres coupées, 3 = budget minimal.
    pub tier: u8,
    over_count: u16,
    under_count: u16,
}

impl Default for AdaptiveBudget {
    fn default() -> Self {
        Self {
            active: false,
            target_ms: 16.5,
            tier: 0,
            over_count: 0,
            under_count: 0,
        }
    }
}

impl AdaptiveBudget {
    pub fn enabled(target_fps: f32) -> Self {
        Self {
            active: true,
            target_ms: 1000.0 / target_fps.clamp(24.0, 144.0),
            ..Default::default()
        }
    }

    pub fn sample_frame(&mut self, dt_ms: f32) -> bool {
        if !self.active || !dt_ms.is_finite() {
            return false;
        }
        let prev = self.tier;
        if dt_ms > self.target_ms * 1.15 {
            self.under_count = 0;
            self.over_count = self.over_count.saturating_add(1);
            if self.over_count >= 24 && self.tier < 3 {
                self.tier += 1;
                self.over_count = 0;
            }
        } else if dt_ms < self.target_ms * 0.80 {
            self.over_count = 0;
            self.under_count = self.under_count.saturating_add(1);
            if self.under_count >= 90 && self.tier > 0 {
                self.tier -= 1;
                self.under_count = 0;
            }
        } else {
            self.over_count = self.over_count.saturating_sub(1);
            self.under_count = self.under_count.saturating_sub(1);
        }
        self.tier != prev
    }

    pub fn scaled_tree_radius(&self, base: f64) -> f64 {
        let factor = match self.tier {
            0 => 1.0,
            1 => 0.72,
            2 => 0.55,
            _ => 0.40,
        };
        (base * factor).max(500.0).min(base)
    }

    pub fn scaled_bati_radius(&self, base: f64) -> f64 {
        let factor = match self.tier {
            0 => 1.0,
            1 => 0.80,
            2 => 0.65,
            _ => 0.50,
        };
        (base * factor).max(1_500.0).min(base)
    }
}

pub fn adaptive_tick(
    args: Res<crate::Args>,
    time: Res<Time>,
    mut budget: Option<ResMut<AdaptiveBudget>>,
    settings: Res<GfxSettings>,
    mut trees: ResMut<TreesData>,
    mut bati: ResMut<BatiData>,
    mut suns: Query<&mut DirectionalLight, With<crate::sky::SunLight>>,
) {
    let Some(b) = budget.as_deref_mut() else {
        return;
    };
    if !b.active {
        return;
    }
    let dt_ms = time.delta_secs() * 1000.0;
    if b.sample_frame(dt_ms) {
        trees.radius = b.scaled_tree_radius(settings.tree_radius);
        bati.radius = b.scaled_bati_radius(settings.building_radius);
        let allow_shadows = !args.no_shadows
            && matches!(settings.quality, Quality::High | Quality::Ultra)
            && b.tier < 2;
        for mut sun in &mut suns {
            sun.shadow_maps_enabled = allow_shadows;
        }
    }
}
