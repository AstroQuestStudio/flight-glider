//! Preuve que la forêt est réellement soumise à la carte graphique pendant le banc (`forest_proof`, schéma
//! `fg.forest.1`, contrôlé par `tools/preuve_foret.py`).
//!
//! Sans elle, un banc lancé avant la fin de la fabrication de la forêt (ou avec un atlas manquant) mesurait une scène
//! vide et l'annonçait comme un gain. Ici le monde de rendu compte, pour la **vue principale seulement** (ni
//! rétroviseur ni vues latérales), les commandes d'imposteurs tentées, les instances réellement passées à
//! `draw_indexed` et les sauts ; chaque relevé porte le numéro d'image du monde principal. Rien n'est relu sur la carte
//! graphique : un dessin encodé ne prouve pas qu'il a produit des pixels, l'image se contrôle à part.
//!
//! La preuve n'est établie qu'avec `--bench` et `--attendre-terrain`, forêt active. Elle n'est recevable qu'en caméra
//! fixe (`--cam-fixe … --vue poursuite`) : une population qui change pendant la mesure est comptée comme instable.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bevy::{
    ecs::{
        query::ROQueryItem,
        system::{SystemParam, SystemParamItem, lifetimeless::SRes},
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_phase::{PhaseItem, RenderCommand, RenderCommandResult, TrackedRenderPass},
        sync_world::MainEntity,
        view::ExtractedView,
    },
};

use crate::foret_gpu::OCTETS_PAR_ARBRE;
use crate::foret_view::{ForetEnFabrication, TreesData, TreesView};
use crate::scene::MainCamera;
use crate::{Args, Clock, RenderOrigin, TerrainSeed};

/// Images stables exigées avant l'échauffement.
pub const IMAGES_STABLES: u32 = 60;
/// Retard maximal (images) du dernier relevé du rendu pour le croire encore d'actualité.
const RETARD_MAX: u64 = 4;
/// Octets d'une instance qui font l'identité d'un arbre : pied, forme et teinte RVB. Le quatrième octet de teinte
/// (graine de rendu) n'en fait pas partie.
const OCTETS_IDENTITE: usize = OCTETS_PAR_ARBRE - 1;

/// Ce que la vue principale a soumis pendant une image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trame {
    pub image: u64,
    /// Commandes d'imposteurs lancées, et menées jusqu'à `draw_indexed`.
    pub tentatives: u32,
    pub dessins: u32,
    pub instances: u64,
}

impl Trame {
    /// Au moins un arbre soumis et aucune commande sautée.
    pub fn saine(&self) -> bool {
        self.instances > 0 && self.dessins == self.tentatives
    }
}

/// Relevés renvoyés par le monde de rendu.
#[derive(Default)]
pub struct Journal {
    derniere: Option<Trame>,
    mesurees: Vec<Trame>,
    /// Instances des cellules dessinées pendant la mesure.
    cellules: HashMap<MainEntity, Arc<[u8]>>,
}

/// Lien entre les deux mondes : consignes du banc (copiées à chaque image) et journal partagé.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub struct Preuve {
    pub active: bool,
    /// Numéro d'image du monde principal.
    pub image: u64,
    /// L'image courante fait partie de la mesure.
    pub echantillon: bool,
    pub camera: Option<Entity>,
    journal: Arc<Mutex<Journal>>,
}

impl Preuve {
    fn journal(&self) -> MutexGuard<'_, Journal> {
        self.journal.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn vue_principale(&self, vue: &ExtractedView) -> bool {
        self.active
            && self
                .camera
                .is_some_and(|c| vue.retained_view_entity.main_entity == MainEntity::from(c))
    }
}

#[derive(Default)]
struct EnCours {
    trame: Trame,
    cellules: Vec<(MainEntity, Arc<[u8]>)>,
}

/// Compteurs de l'image en cours de rendu.
#[derive(Resource, Default)]
pub struct Compteurs(Mutex<EnCours>);

impl Compteurs {
    fn en_cours(&self) -> MutexGuard<'_, EnCours> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Une commande de dessin a été encodée pour `nombre` arbres.
    pub fn dessin(
        &self,
        preuve: &Preuve,
        vue: &ExtractedView,
        cellule: MainEntity,
        instances: &Arc<[u8]>,
        nombre: u32,
    ) {
        if !preuve.vue_principale(vue) {
            return;
        }
        let mut c = self.en_cours();
        c.trame.dessins += 1;
        c.trame.instances += u64::from(nombre);
        if preuve.echantillon {
            c.cellules.push((cellule, instances.clone()));
        }
    }
}

/// Première commande du dessin de forêt : compte la tentative avant tout ce qui peut la faire sauter (programme pas
/// encore compilé, atlas absent, tampon manquant).
pub struct CompterTentative;

impl<P: PhaseItem> RenderCommand<P> for CompterTentative {
    type Param = (SRes<Preuve>, SRes<Compteurs>);
    type ViewQuery = &'static ExtractedView;
    type ItemQuery = ();

    fn render<'w>(
        _: &P,
        vue: ROQueryItem<'w, '_, Self::ViewQuery>,
        _: Option<ROQueryItem<'w, '_, Self::ItemQuery>>,
        (preuve, compteurs): SystemParamItem<'w, '_, Self::Param>,
        _: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        if preuve.vue_principale(vue) {
            compteurs.en_cours().trame.tentatives += 1;
        }
        RenderCommandResult::Success
    }
}

fn relever(preuve: Res<Preuve>, compteurs: Res<Compteurs>) {
    let fait = std::mem::take(&mut *compteurs.en_cours());
    if !preuve.active {
        return;
    }
    let trame = Trame {
        image: preuve.image,
        ..fait.trame
    };
    let mut journal = preuve.journal();
    journal.derniere = Some(trame);
    if preuve.echantillon {
        journal.mesurees.push(trame);
        journal.cellules.extend(fait.cellules);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Preuve>()
        .add_plugins(ExtractResourcePlugin::<Preuve>::default());
    let Some(rendu) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    rendu
        .init_resource::<Preuve>()
        .init_resource::<Compteurs>()
        .add_systems(Render, relever.in_set(RenderSystems::Cleanup));
}

/// Empreinte FNV-1a 64 bits : stable d'une exécution et d'une version de Rust à l'autre.
#[derive(Clone, Copy)]
pub struct Empreinte(u64);

impl Default for Empreinte {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Empreinte {
    pub fn octets(&mut self, o: &[u8]) {
        for &b in o {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    pub fn entier(&mut self, v: u64) {
        self.octets(&v.to_le_bytes());
    }

    pub fn reel(&mut self, v: f64) {
        self.entier(v.to_bits());
    }

    pub fn texte(&mut self, t: &str) {
        self.entier(t.len() as u64);
        self.octets(t.as_bytes());
    }

    pub fn valeur(self) -> u64 {
        self.0
    }
}

/// Identité d'une population : clés d'arbres triées, tirées des instances réellement dessinées.
fn population<'a>(cellules: impl Iterator<Item = &'a Arc<[u8]>>) -> String {
    let mut cles: Vec<u64> = cellules
        .flat_map(|c| c.as_chunks::<OCTETS_PAR_ARBRE>().0)
        .map(|arbre| {
            let mut e = Empreinte::default();
            e.octets(&arbre[..OCTETS_IDENTITE]);
            e.valeur()
        })
        .collect();
    cles.sort_unstable();
    let mut e = Empreinte::default();
    for c in &cles {
        e.entier(*c);
    }
    format!("pop-{}-{:016x}", cles.len(), e.valeur())
}

/// L'objet `forest_proof` du rapport de banc.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RapportForet {
    pub ready_frame: u64,
    pub first_sample: u64,
    pub last_sample: u64,
    pub timed_out: bool,
    pub sampled_frames: u64,
    pub frames_with_draws: u64,
    pub min_instances: u64,
    pub max_instances: u64,
    pub unready_frames: u64,
    pub skipped_draws: u64,
    pub input_id: String,
    pub view_id: String,
    pub population_id: String,
}

impl RapportForet {
    /// Additionne les relevés des images `first_sample..=last_sample`.
    pub fn compter(&mut self, trames: &[Trame]) {
        let dans = self.first_sample..=self.last_sample;
        let (mut bas, mut haut) = (u64::MAX, 0);
        for t in trames.iter().filter(|t| dans.contains(&t.image)) {
            self.sampled_frames += 1;
            self.frames_with_draws += u64::from(t.instances > 0);
            self.skipped_draws += u64::from(t.tentatives.saturating_sub(t.dessins));
            bas = bas.min(t.instances);
            haut = haut.max(t.instances);
        }
        self.min_instances = if self.sampled_frames > 0 { bas } else { 0 };
        self.max_instances = haut;
    }

    /// Pourquoi la preuve est irrecevable (mêmes règles que `tools/preuve_foret.py`), `None` si elle tient.
    pub fn defaut(&self, images: usize) -> Option<&'static str> {
        let n = images as u64;
        if self.timed_out {
            Some("attente expirée")
        } else if self.ready_frame + u64::from(IMAGES_STABLES) > self.first_sample {
            Some("moins de 60 images stables avant la mesure")
        } else if n < 100 {
            Some("série trop courte")
        } else if (self.last_sample + 1).checked_sub(self.first_sample) != Some(n) {
            Some("fenêtre de mesure incohérente")
        } else if self.sampled_frames != n {
            Some("relevés du rendu manquants")
        } else if self.frames_with_draws != n {
            Some("images sans arbre dessiné")
        } else if self.unready_frames > 0 {
            Some("forêt instable pendant la mesure (caméra fixe exigée)")
        } else if self.skipped_draws > 0 {
            Some("commandes de dessin sautées")
        } else if self.min_instances < 1 || self.min_instances > self.max_instances {
            Some("population vide ou incohérente")
        } else {
            None
        }
    }

    /// Passage à refuser dès le programme (code de sortie non nul) : attente expirée, compteurs indisponibles ou forêt
    /// jamais dessinée. Les autres défauts restent écrits au rapport, que le contrôle refusera.
    pub fn sans_preuve(&self, images: usize) -> bool {
        self.timed_out || self.sampled_frames != images as u64 || self.frames_with_draws == 0
    }

    pub fn to_json(&self) -> String {
        let mut o = String::from("{\n    \"schema\": \"fg.forest.1\"");
        for (nom, v) in [
            ("ready_frame", self.ready_frame),
            ("first_sample", self.first_sample),
            ("last_sample", self.last_sample),
            ("sampled_frames", self.sampled_frames),
            ("frames_with_draws", self.frames_with_draws),
            ("min_instances", self.min_instances),
            ("max_instances", self.max_instances),
            ("unready_frames", self.unready_frames),
            ("skipped_draws", self.skipped_draws),
        ] {
            let _ = write!(o, ",\n    \"{nom}\": {v}");
        }
        let _ = write!(o, ",\n    \"timed_out\": {}", self.timed_out);
        // Identifiants faits ici de lettres, chiffres et tirets : rien à échapper.
        for (nom, v) in [
            ("input_id", &self.input_id),
            ("view_id", &self.view_id),
            ("population_id", &self.population_id),
        ] {
            let _ = write!(o, ",\n    \"{nom}\": \"{v}\"");
        }
        o.push_str("\n  }");
        o
    }
}

/// Ce que le banc retient d'une image à l'autre.
#[derive(Default)]
pub struct Suivi {
    ready_frame: Option<u64>,
    first_sample: Option<u64>,
    last_sample: u64,
    unready_frames: u64,
    vues: BTreeSet<u64>,
}

/// La part « forêt » du banc (voir `scene::bench`).
#[derive(SystemParam)]
pub struct BancForet<'w, 's> {
    preuve: ResMut<'w, Preuve>,
    vue: Option<Res<'w, TreesView>>,
    fabrication: Option<Res<'w, ForetEnFabrication>>,
    data: Option<Res<'w, TreesData>>,
    terrain: Option<Res<'w, TerrainSeed>>,
    clock: Res<'w, Clock>,
    origine: Res<'w, RenderOrigin>,
    camera: Query<'w, 's, (Entity, &'static Transform, &'static Camera), With<MainCamera>>,
    suivi: Local<'s, Suivi>,
}

impl BancForet<'_, '_> {
    /// Au début de chaque image du banc. La preuve n'est demandée qu'avec `--attendre-terrain` et la forêt active.
    pub fn nouvelle_image(&mut self, args: &Args) {
        let active = args.wait_terrain
            && !args.no_trees
            && self.data.as_ref().is_some_and(|d| d.radius > 0.0);
        let camera = self.camera.single().ok().map(|c| c.0);
        let preuve = &mut *self.preuve;
        preuve.active = active;
        preuve.image += 1;
        preuve.echantillon = false;
        preuve.camera = camera;
    }

    fn stable(&self) -> bool {
        self.fabrication.is_none() && self.vue.as_ref().is_some_and(|v| v.stable)
    }

    /// Fabriquée, installée, population établie et dernière image dessinée sans saut. Vrai sans preuve demandée.
    pub fn prete(&self) -> bool {
        if !self.preuve.active {
            return true;
        }
        self.stable()
            && self
                .preuve
                .journal()
                .derniere
                .is_some_and(|t| t.saine() && t.image + RETARD_MAX >= self.preuve.image)
    }

    /// Pendant l'attente : note le début de la série d'images stables en cours.
    pub fn attente(&mut self, images_calmes: u32) {
        match images_calmes {
            0 => self.suivi.ready_frame = None,
            1 => self.suivi.ready_frame = Some(self.preuve.image),
            _ => {}
        }
    }

    /// L'image courante est mesurée.
    pub fn echantillon(&mut self) {
        if !self.preuve.active {
            return;
        }
        self.preuve.echantillon = true;
        let image = self.preuve.image;
        self.suivi.first_sample.get_or_insert(image);
        self.suivi.last_sample = image;
        if !self.stable() {
            self.suivi.unready_frames += 1;
        }
        if let Some(v) = self.empreinte_vue() {
            self.suivi.vues.insert(v);
        }
    }

    /// Le relevé de la dernière image mesurée est arrivé.
    pub fn releves_complets(&self) -> bool {
        !self.preuve.active
            || self
                .preuve
                .journal()
                .derniere
                .is_some_and(|t| t.image >= self.suivi.last_sample)
    }

    /// `None` si aucune preuve n'est demandée.
    pub fn rapport(&self, args: &Args, expire: bool) -> Option<RapportForet> {
        if !self.preuve.active {
            return None;
        }
        let journal = self.preuve.journal();
        let mut r = RapportForet {
            ready_frame: self.suivi.ready_frame.unwrap_or(0),
            first_sample: self.suivi.first_sample.unwrap_or(0),
            last_sample: self.suivi.last_sample,
            timed_out: expire,
            unready_frames: self.suivi.unready_frames,
            input_id: self.empreinte_entrees(args),
            view_id: self.identifiant_vues(),
            population_id: population(journal.cellules.values()),
            ..default()
        };
        r.compter(&journal.mesurees);
        Some(r)
    }

    /// Caméra principale : place dans le monde (au centimètre), orientation, projection et taille de l'image.
    fn empreinte_vue(&self) -> Option<u64> {
        let (_, t, camera) = self.camera.single().ok()?;
        let taille = camera.physical_viewport_size()?;
        let mut e = Empreinte::default();
        let o = self.origine.0;
        let place = [
            f64::from(t.translation.x) + o.x,
            f64::from(t.translation.y),
            f64::from(t.translation.z) - o.y,
        ];
        for v in place {
            e.entier((v * 100.0).round() as i64 as u64);
        }
        let axes = [t.rotation * Vec3::NEG_Z, t.rotation * Vec3::Y];
        let projection = camera.clip_from_view().to_cols_array();
        for v in axes.iter().flat_map(|a| a.to_array()).chain(projection) {
            e.entier((f64::from(v) * 1e4).round() as i64 as u64);
        }
        e.entier(u64::from(taille.x));
        e.entier(u64::from(taille.y));
        Some(e.valeur())
    }

    fn identifiant_vues(&self) -> String {
        let mut e = Empreinte::default();
        for v in &self.suivi.vues {
            e.entier(*v);
        }
        format!("vue-{}-{:016x}", self.suivi.vues.len(), e.valeur())
    }

    /// Terrain, lieu, saison, météo, réglages et données de la forêt.
    fn empreinte_entrees(&self, args: &Args) -> String {
        let mut e = Empreinte::default();
        if let Some(t) = &self.terrain {
            e.entier(t.seed);
            e.entier(u64::from(t.ortho.is_some()));
        }
        let l = &args.lancement;
        if let Some((ident, lat, lon)) = &l.stream_site {
            e.texte(ident);
            e.reel(*lat);
            e.reel(*lon);
        }
        e.texte(l.lyon.as_deref().unwrap_or(""));
        e.entier(u64::from(l.month.unwrap_or(7)));
        let vent = self.clock.sim.atmo.cond.wind;
        e.reel(vent.0);
        e.reel(vent.1);
        if let Some(d) = &self.data {
            d.empreinte(&mut e);
        }
        format!("entrees-{:016x}", e.valeur())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trame(image: u64, tentatives: u32, dessins: u32, instances: u64) -> Trame {
        Trame {
            image,
            tentatives,
            dessins,
            instances,
        }
    }

    fn rapport(f: impl Fn(u64) -> Trame) -> RapportForet {
        let mut r = RapportForet {
            ready_frame: 15,
            first_sample: 75,
            last_sample: 274,
            input_id: "entrees-1".into(),
            view_id: "vue-1".into(),
            population_id: "pop-1".into(),
            ..default()
        };
        let trames: Vec<Trame> = (60..300).map(f).collect();
        r.compter(&trames);
        r
    }

    #[test]
    fn une_foret_dessinee_a_chaque_image_est_prouvee() {
        let r = rapport(|k| trame(k, 12, 12, 658));
        assert_eq!(r.defaut(200), None);
        assert!(!r.sans_preuve(200));
        assert_eq!((r.sampled_frames, r.frames_with_draws), (200, 200));
        assert_eq!((r.min_instances, r.max_instances), (658, 658));
        let json = r.to_json();
        assert!(json.contains("\"schema\": \"fg.forest.1\""));
        assert!(json.contains("\"timed_out\": false"));
        assert!(json.contains("\"min_instances\": 658"));
    }

    #[test]
    fn atlas_retire_programme_absent_et_vue_vide_ne_reussissent_jamais() {
        // Atlas retiré : les commandes partent mais sautent. Programme pas compilé : la même chose, avant
        // `SetItemPipeline`. Vue vide : aucune commande.
        for (tentatives, dessins, instances) in [(12, 0, 0), (12, 0, 0), (0, 0, 0)] {
            assert!(!trame(1, tentatives, dessins, instances).saine());
            let r = rapport(|k| trame(k, tentatives, dessins, instances));
            assert!(r.defaut(200).is_some());
            assert!(r.sans_preuve(200));
        }
    }

    #[test]
    fn un_saut_une_image_vide_ou_un_releve_manquant_font_tomber_la_preuve() {
        let saut = rapport(|k| trame(k, 12, if k == 100 { 11 } else { 12 }, 658));
        assert_eq!(saut.skipped_draws, 1);
        assert_eq!(saut.defaut(200), Some("commandes de dessin sautées"));
        let vide = rapport(|k| {
            let n = u32::from(k != 100);
            trame(k, n, n, u64::from(n) * 658)
        });
        assert_eq!(vide.defaut(200), Some("images sans arbre dessiné"));
        let trou = rapport(|k| trame(if k == 100 { 9_999 } else { k }, 1, 1, 5));
        assert_eq!(trou.defaut(200), Some("relevés du rendu manquants"));
        assert!(trou.sans_preuve(200));
        let mut expiree = rapport(|k| trame(k, 1, 1, 5));
        expiree.timed_out = true;
        assert!(expiree.defaut(200).is_some() && expiree.sans_preuve(200));
        let mut tot = rapport(|k| trame(k, 1, 1, 5));
        tot.ready_frame = 30;
        assert!(tot.defaut(200).is_some());
    }

    #[test]
    fn la_population_ne_depend_ni_de_l_ordre_ni_de_la_graine_de_rendu() {
        let arbre = |x: u8, graine: u8| {
            let mut a = [x; OCTETS_PAR_ARBRE];
            a[OCTETS_PAR_ARBRE - 1] = graine;
            a
        };
        let cellule = |arbres: &[[u8; OCTETS_PAR_ARBRE]]| Arc::<[u8]>::from(arbres.concat());
        let a = [
            cellule(&[arbre(1, 0), arbre(2, 0)]),
            cellule(&[arbre(3, 0)]),
        ];
        let b = [
            cellule(&[arbre(3, 9)]),
            cellule(&[arbre(2, 7), arbre(1, 5)]),
        ];
        assert_eq!(population(a.iter()), population(b.iter()));
        assert!(population(a.iter()).starts_with("pop-3-"));
        assert_ne!(population(a.iter()), population(a[..1].iter()));
    }
}
