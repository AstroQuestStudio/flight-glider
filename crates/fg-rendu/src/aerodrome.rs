//! Aérodrome décrit par une fiche `assets/aerodromes/<OACI>.json` : balises de la bande, manche à air, hangars sur leurs
//! emprises réelles, radôme et appareils stationnés. Sans fiche, `airfield_view` dresse un terrain générique.
//!
//! Les positions viennent de relevés (sources dans chaque fiche) ; les détails qu'aucune vue aérienne ne montre (bardage,
//! portes, nervures) sont des choix d'habillage.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use fg_sim::fg_base::DVec3;
use serde_json::Value;

use crate::TerrainSeed;
use crate::airfield_view::{AirfieldProp, WindsockPivot};

pub type Point = (f64, f64);

#[derive(Debug, Clone, PartialEq)]
pub struct Hangar {
    /// Quatre coins (latitude, longitude), dans l'ordre du tour.
    pub coins: [Point; 4],
    /// Hauteur à l'égout (m).
    pub hauteur: f64,
    pub toit: [u8; 3],
    /// Cap (degrés depuis le nord) vers lequel regardent les portes.
    pub portes: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Balise {
    pub p: Point,
    /// Cap du grand côté.
    pub cap: f64,
    pub long: f64,
    pub large: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub p: Point,
    pub cap: f64,
    pub avion: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Radome {
    pub p: Point,
    /// Hauteur du centre de la sphère (m).
    pub hauteur: f64,
    pub rayon: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fiche {
    /// Seuils et largeur (m) de la bande en herbe.
    pub piste: Option<(Point, Point, f64)>,
    pub balises: Vec<Balise>,
    pub manche_a_air: Option<Point>,
    pub radome: Option<Radome>,
    pub hangars: Vec<Hangar>,
    pub stationnement: Vec<Place>,
    /// Aires revêtues (nature « asphalte » ou « jaune ») que la BD TOPO n'a pas.
    pub aires: Vec<(String, Vec<Point>)>,
    /// Lignes peintes : extrémités et largeur (m).
    pub lignes: Vec<(Point, Point, f64)>,
    /// Petites balises rondes des voies de circulation.
    pub balises_rondes: Vec<Point>,
    /// Remorques à planeur garées : extrémités (attelage en premier).
    pub remorques: Vec<(Point, Point)>,
    /// Voitures garées : position et cap de l'avant (degrés).
    pub voitures: Vec<(Point, f64)>,
    /// Pompe d'avitaillement : position et cap.
    pub pompe: Option<(Point, f64)>,
}

fn point(v: &Value) -> Option<Point> {
    Some((v.get(0)?.as_f64()?, v.get(1)?.as_f64()?))
}

/// Lit une fiche ; les éléments mal formés sont ignorés.
pub fn lire(texte: &str) -> Option<Fiche> {
    let v: Value = serde_json::from_str(texte).ok()?;
    let liste = |cle: &str| v[cle].as_array().cloned().unwrap_or_default();
    let nombre = |o: &Value, cle: &str| o[cle].as_f64();
    Some(Fiche {
        piste: (|| {
            let p = &v["piste"];
            Some((point(&p["a"])?, point(&p["b"])?, p["largeur"].as_f64()?))
        })(),
        balises: liste("balises")
            .iter()
            .filter_map(|b| {
                Some(Balise {
                    p: point(&b["p"])?,
                    cap: nombre(b, "cap")?,
                    long: nombre(b, "long")?,
                    large: nombre(b, "large")?,
                })
            })
            .collect(),
        manche_a_air: point(&v["manche_a_air"]),
        radome: (|| {
            let r = &v["radome"];
            Some(Radome {
                p: point(&r["p"])?,
                hauteur: r["hauteur"].as_f64()?,
                rayon: r["rayon"].as_f64()?,
            })
        })(),
        hangars: liste("hangars")
            .iter()
            .filter_map(|h| {
                let coins: Vec<Point> = h["coins"].as_array()?.iter().filter_map(point).collect();
                let toit = h["toit"].as_array()?;
                let c = |i: usize| toit.get(i)?.as_u64().map(|x| x.min(255) as u8);
                Some(Hangar {
                    coins: coins.try_into().ok()?,
                    hauteur: nombre(h, "hauteur")?,
                    toit: [c(0)?, c(1)?, c(2)?],
                    portes: nombre(h, "portes")?,
                })
            })
            .collect(),
        stationnement: liste("stationnement")
            .iter()
            .filter_map(|s| {
                Some(Place {
                    p: point(&s["p"])?,
                    cap: nombre(s, "cap")?,
                    avion: s["type"] == "avion",
                })
            })
            .collect(),
        aires: liste("aires")
            .iter()
            .filter_map(|a| {
                let contour: Vec<Point> =
                    a["contour"].as_array()?.iter().filter_map(point).collect();
                (contour.len() >= 3)
                    .then(|| (a["nature"].as_str().unwrap_or_default().into(), contour))
            })
            .collect(),
        lignes: liste("lignes")
            .iter()
            .filter_map(|l| Some((point(&l["a"])?, point(&l["b"])?, nombre(l, "largeur")?)))
            .collect(),
        balises_rondes: liste("balises_rondes").iter().filter_map(point).collect(),
        remorques: liste("remorques")
            .iter()
            .filter_map(|r| Some((point(&r["a"])?, point(&r["b"])?)))
            .collect(),
        voitures: liste("voitures")
            .iter()
            .filter_map(|c| Some((point(&c["p"])?, nombre(c, "cap")?)))
            .collect(),
        pompe: (|| Some((point(&v["pompe"]["p"])?, v["pompe"]["cap"].as_f64()?)))(),
    })
}

/// Fiche du terrain `ident` (« LFAS » ou « LFAS@48.92_-0.15 »), s'il en a une.
pub fn charger(ident: &str) -> Option<Fiche> {
    let code = ident
        .split('@')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    if code.len() < 2 || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let octets = crate::glb_aircraft::read_asset_bytes(&format!("assets/aerodromes/{code}.json"))?;
    lire(std::str::from_utf8(&octets).ok()?)
}

fn dedans(p: Point, contour: &[Point]) -> bool {
    let mut oui = false;
    for i in 0..contour.len() {
        let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            oui = !oui;
        }
    }
    oui
}

/// Sol occupé par les constructions de la fiche, en repère local.
pub struct Couvert {
    hangars: Vec<[Point; 4]>,
    radome: Option<(Point, f64)>,
}

impl Couvert {
    /// Le point tombe sur un hangar ou sur le radôme : le bâtiment générique de la BD TOPO n'y est pas dressé.
    pub fn contient(&self, p: Point) -> bool {
        self.hangars.iter().any(|h| dedans(p, h))
            || self
                .radome
                .is_some_and(|(c, r)| (p.0 - c.0).hypot(p.1 - c.1) < r)
    }
}

impl Fiche {
    /// Projeté une fois pour toutes : `local_site` consulte la base des aérodromes, trop lent pour chaque bâtiment.
    pub fn couvert(&self, site: Point) -> Couvert {
        let local = |q: Point| crate::monde_stream::local_site(site, q.0, q.1);
        Couvert {
            hangars: self.hangars.iter().map(|h| h.coins.map(local)).collect(),
            radome: self.radome.as_ref().map(|r| (local(r.p), r.rayon + 3.0)),
        }
    }
}

/// Maillage en repère de rendu (x est, y haut, z sud), à faces planes.
#[derive(Default)]
struct Forme {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    /// Coordonnées en mètres, à plat sur chaque face : `u` horizontal, `v` descend la plus grande pente.
    uv: Vec<[f32; 2]>,
    i: Vec<u32>,
    /// Couleur de sommet : patine de la tôle (blanc : neuve).
    c: Vec<[f32; 4]>,
    /// Teinte des faces à venir ; `None` : blanc.
    teinte: Option<Vec3>,
}

/// Éclaboussures et poussière : la tôle est brunie au ras du sol et propre passé 1,3 m. Dosage à l'œil, NON VÉRIFIÉ.
fn salissure(y: f32) -> Vec3 {
    let t = (y / 1.3).clamp(0.0, 1.0);
    Vec3::new(0.68, 0.63, 0.55).lerp(Vec3::ONE, t * t * (3.0 - 2.0 * t))
}

impl Forme {
    fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let base = self.p.len() as u32;
        let travers = Vec3::Y.cross(n).normalize_or(Vec3::X);
        let montee = n.cross(travers);
        for v in [a, b, c] {
            self.p.push(v.to_array());
            self.n.push(n.to_array());
            self.uv.push([v.dot(travers), -v.dot(montee)]);
            let teinte = self.teinte.unwrap_or(Vec3::ONE) * salissure(v.y);
            self.c.push(teinte.extend(1.0).to_array());
        }
        self.i.extend([base, base + 1, base + 2]);
    }

    /// Face a→b→c→d, visible du côté où les sommets tournent dans le sens direct.
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.triangle(a, b, c);
        self.triangle(a, c, d);
    }

    /// Face a→b→c→d tournée vers `dehors`, quel que soit le sens des sommets donnés.
    fn face(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, dehors: Vec3) {
        if (b - a).cross(c - a).dot(dehors) >= 0.0 {
            self.quad(a, b, c, d);
        } else {
            self.quad(b, a, d, c);
        }
    }

    /// Boîte de centre `c`, d'axes `u`, `v`, `w` (demi-côtés compris dans leur longueur), avec `u × v = w` en direction.
    fn boite(&mut self, c: Vec3, u: Vec3, v: Vec3, w: Vec3) {
        let s = |i: f32, j: f32, k: f32| c + u * i + v * j + w * k;
        for (a, b, d, e) in [
            (
                s(-1., -1., 1.),
                s(1., -1., 1.),
                s(1., 1., 1.),
                s(-1., 1., 1.),
            ),
            (
                s(1., -1., -1.),
                s(-1., -1., -1.),
                s(-1., 1., -1.),
                s(1., 1., -1.),
            ),
            (
                s(1., -1., 1.),
                s(1., -1., -1.),
                s(1., 1., -1.),
                s(1., 1., 1.),
            ),
            (
                s(-1., -1., -1.),
                s(-1., -1., 1.),
                s(-1., 1., 1.),
                s(-1., 1., -1.),
            ),
            (
                s(-1., 1., 1.),
                s(1., 1., 1.),
                s(1., 1., -1.),
                s(-1., 1., -1.),
            ),
            (
                s(-1., -1., -1.),
                s(1., -1., -1.),
                s(1., -1., 1.),
                s(-1., -1., 1.),
            ),
        ] {
            self.quad(a, b, d, e);
        }
    }

    fn maillage(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.c)
        .with_inserted_indices(Indices::U32(self.i))
    }
}

/// Les pièces d'un hangar, chacune d'une matière, autour de son centre posé au sol.
struct Pieces {
    bardage: Forme,
    toit: Forme,
    portes: Forme,
    acier: Forme,
    jour: Forme,
    dalle: Forme,
}

/// Construit le hangar d'emprise `coins` (mètres autour du centre, x est, y nord).
fn batir_hangar(coins: [Point; 4], hauteur: f32, portes: f64, clair: bool) -> Pieces {
    let mut p = Pieces {
        bardage: Forme::default(),
        toit: Forme::default(),
        portes: Forme::default(),
        acier: Forme::default(),
        jour: Forme::default(),
        dalle: Forme::default(),
    };
    let v = |q: Point| Vec3::new(q.0 as f32, 0.0, -q.1 as f32);
    let c: Vec<Vec3> = coins.iter().copied().map(v).collect();
    // Rectangle aligné sur le plus long côté.
    let cote = |i: usize| c[(i + 1) % 4] - c[i];
    let long = (0..4)
        .max_by(|&i, &j| cote(i).length().total_cmp(&cote(j).length()))
        .unwrap_or(0);
    let a = cote(long).normalize_or(Vec3::X);
    let b = Vec3::new(-a.z, 0.0, a.x);
    let demi = |axe: Vec3| c.iter().map(|q| q.dot(axe).abs()).sum::<f32>() / 4.0;
    let (la, lb) = (demi(a), demi(b));
    let haut = Vec3::Y * hauteur;
    let fond = Vec3::Y * -0.4;
    let faite = Vec3::Y * (hauteur + lb * 0.24);
    // Quatre murs : (début, fin, normale sortante).
    let coin = |sa: f32, sb: f32| a * (la * sa) + b * (lb * sb);
    let murs = [
        (coin(-1., 1.), coin(1., 1.), b),
        (coin(1., 1.), coin(1., -1.), a),
        (coin(1., -1.), coin(-1., -1.), -b),
        (coin(-1., -1.), coin(-1., 1.), -a),
    ];
    let voulu = {
        let r = (portes as f32).to_radians();
        Vec3::new(r.sin(), 0.0, -r.cos())
    };
    let facade = (0..4)
        .max_by(|&i, &j| murs[i].2.dot(voulu).total_cmp(&murs[j].2.dot(voulu)))
        .unwrap_or(0);
    // Une graine par hangar : deux voisins n'ont pas les mêmes plaques.
    let graine = coins
        .iter()
        .fold(0.0f64, |s, c| s + c.0 * 12.9898 + c.1 * 78.233);
    let tirage = |k: usize| {
        ((graine + k as f64 * 37.719).sin() * 43_758.545)
            .fract()
            .abs() as f32
    };
    let pied = Vec3::Y * 1.3f32.min(hauteur * 0.5);
    for (m, &(x, y, n)) in murs.iter().enumerate() {
        // Plaque par plaque : la tôle d'un vieux mur n'a pas partout le même gris.
        let plaques = (x.distance(y) / 2.1).round().max(1.0) as usize;
        for k in 0..plaques {
            let u = x.lerp(y, k as f32 / plaques as f32);
            let v = x.lerp(y, (k + 1) as f32 / plaques as f32);
            p.bardage.teinte = Some(Vec3::splat(0.95 + 0.08 * tirage(100 * m + k)));
            p.bardage.face(u + fond, v + fond, v + pied, u + pied, n);
            p.bardage.face(u + pied, v + pied, v + haut, u + haut, n);
        }
    }
    p.bardage.teinte = None;
    // Pignons et toit à deux pans, faîtage dans le grand axe.
    for s in [-1.0f32, 1.0] {
        let (g, d) = (coin(s, s) + haut, coin(s, -s) + haut);
        p.bardage.triangle(g, d, a * (la * s) + faite);
    }
    let debord = 0.3;
    for s in [-1.0f32, 1.0] {
        let bas =
            |sa: f32| a * ((la + debord) * sa) + b * ((lb + debord) * s) + haut - Vec3::Y * 0.07;
        let cime = |sa: f32| a * ((la + debord) * sa) + faite + Vec3::Y * 0.04;
        let dehors = (b * s + Vec3::Y * 2.0).normalize();
        let (x, y) = if s > 0.0 { (-1.0, 1.0) } else { (1.0, -1.0) };
        let plaques = (la * 2.0 / 2.4).round().max(1.0) as usize;
        for k in 0..plaques {
            let f = |j: usize| x + (y - x) * j as f32 / plaques as f32;
            let h = tirage(1_000 + k + if s > 0.0 { 500 } else { 0 });
            // Une plaque sur dix a rouillé ou a été changée.
            p.toit.teinte = Some(if h > 0.9 {
                Vec3::new(0.84, 0.72, 0.62)
            } else {
                Vec3::splat(0.9 + 0.14 * h)
            });
            p.toit
                .face(bas(f(k)), bas(f(k + 1)), cime(f(k + 1)), cime(f(k)), dehors);
        }
        p.toit.teinte = None;
        // Gouttière au bas du pan et descentes aux deux bouts.
        let egout = b * ((lb + debord + 0.07) * s) + Vec3::Y * (hauteur - 0.14);
        p.acier.boite(
            egout,
            a * (la + debord),
            Vec3::Y * 0.07,
            a.cross(Vec3::Y) * 0.09,
        );
        for bout in [-1.0f32, 1.0] {
            let pied = a * ((la - 0.25) * bout) + b * ((lb + 0.07) * s);
            p.acier.boite(
                pied + Vec3::Y * ((hauteur - 0.2) * 0.5),
                a * 0.055,
                Vec3::Y * ((hauteur - 0.2) * 0.5),
                a.cross(Vec3::Y) * 0.055,
            );
        }
        // Plaques translucides des toits clairs.
        if clair {
            let n = (la / 3.0).round().max(2.0) as i32;
            for k in 0..n {
                let fa = -1.0 + (k as f32 + 0.5) * 2.0 / n as f32;
                let pt = |da: f32, t: f32| bas(fa + da).lerp(cime(fa + da), t) + dehors * 0.09;
                let l = 0.35 / (la + debord);
                // Les deux bords, dans le sens du bas du pan.
                let (g, d) = (l * x, -l * x);
                p.jour
                    .quad(pt(g, 0.3), pt(d, 0.3), pt(d, 0.72), pt(g, 0.72));
            }
        }
    }
    p.acier.boite(
        faite + Vec3::Y * 0.06,
        a * (la + debord),
        Vec3::Y * 0.08,
        a.cross(Vec3::Y) * 0.2,
    );
    // Portes coulissantes, rail et dalle devant la façade.
    let (x, y, n) = murs[facade];
    let milieu = (x + y) * 0.5;
    let t = (y - x).normalize_or(Vec3::X);
    let demi_porte = x.distance(y) * 0.42;
    let haut_porte = if n.dot(a).abs() > 0.5 {
        hauteur * 0.92
    } else {
        hauteur - 0.35
    };
    let vantaux = (demi_porte * 2.0 / 4.0).round().clamp(2.0, 6.0) as usize;
    let large = demi_porte * 2.0 / vantaux as f32;
    for k in 0..vantaux {
        let s = -demi_porte + (k as f32 + 0.5) * large;
        // Vantaux sur deux voies, en quinconce.
        let avance = 0.1 + 0.09 * (k % 2) as f32;
        let centre = milieu + t * s + n * avance + Vec3::Y * (haut_porte * 0.5);
        p.portes.boite(
            centre,
            t * (large * 0.5 - 0.03),
            Vec3::Y * (haut_porte * 0.5),
            t.cross(Vec3::Y) * 0.035,
        );
        for r in [-0.33f32, 0.0, 0.33] {
            p.acier.boite(
                centre + t * (large * r) + n * 0.05,
                t * 0.04,
                Vec3::Y * (haut_porte * 0.48),
                t.cross(Vec3::Y) * 0.025,
            );
        }
    }
    p.acier.boite(
        milieu + n * 0.16 + Vec3::Y * (haut_porte + 0.12),
        t * (demi_porte + 0.5),
        Vec3::Y * 0.11,
        t.cross(Vec3::Y) * 0.14,
    );
    // Soubassement en béton au pied des murs, interrompu devant les portes.
    for (m, &(x, y, n)) in murs.iter().enumerate() {
        let (axe, moitie) = ((y - x).normalize_or(Vec3::X), x.distance(y) * 0.5);
        let centre = (x + y) * 0.5 + n * 0.04 + Vec3::Y * 0.05;
        let mut socle = |s: f32, demi: f32| {
            p.dalle.boite(
                centre + axe * s,
                axe * demi,
                Vec3::Y * 0.4,
                axe.cross(Vec3::Y) * 0.04,
            );
        };
        if m == facade {
            let reste = (moitie - demi_porte) * 0.5;
            socle(-(demi_porte + reste), reste);
            socle(demi_porte + reste, reste);
        } else {
            socle(0.0, moitie);
        }
    }
    p.dalle.boite(
        milieu + n * 2.2 - Vec3::Y * 0.1,
        t * (demi_porte + 0.6),
        Vec3::Y * 0.14,
        t.cross(Vec3::Y) * 2.2,
    );
    p
}

fn matiere(
    materials: &mut Assets<StandardMaterial>,
    couleur: Color,
    rugosite: f32,
    metal: f32,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: couleur,
        perceptual_roughness: rugosite,
        metallic: metal,
        ..default()
    })
}

/// Textures de la tôle fabriquée : couleur, normale et profondeur (blanc au fond, pour la parallaxe).
struct Tole {
    couleur: Handle<Image>,
    normale: Handle<Image>,
    profondeur: Handle<Image>,
}

const TOLE_PX: usize = 1024;

fn fabriquer_tole(images: &mut Assets<Image>) -> Tole {
    use fg_sim::fg_zone::matieres::{Genre, synthetiser};
    let m = synthetiser(Genre::Tole, TOLE_PX);
    let fond: Vec<u8> = m
        .relief
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [255 - p[3], 255 - p[3], 255 - p[3], 255])
        .collect();
    use crate::toits_tuiles::{Carte, carte_depuis_rgba, image_depuis_rgba};
    Tole {
        couleur: images.add(image_depuis_rgba(TOLE_PX, TOLE_PX, &m.couleur, true)),
        normale: images.add(carte_depuis_rgba(
            TOLE_PX,
            TOLE_PX,
            &m.relief,
            Carte::Normales,
        )),
        profondeur: images.add(carte_depuis_rgba(TOLE_PX, TOLE_PX, &fond, Carte::Gris)),
    }
}

/// Matériau PBR de tôle nervurée teintée : relief par la normale et la parallaxe, vus de près.
fn matiere_tole(
    materials: &mut Assets<StandardMaterial>,
    tole: &Tole,
    couleur: Color,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: couleur,
        base_color_texture: Some(tole.couleur.clone()),
        normal_map_texture: Some(tole.normale.clone()),
        depth_map: Some(tole.profondeur.clone()),
        parallax_depth_scale: fg_sim::fg_zone::matieres::TOLE_PROFONDEUR,
        max_parallax_layer_count: 8.0,
        perceptual_roughness: 0.48,
        metallic: 0.35,
        ..default()
    })
}

/// Dresse les éléments fixes de la fiche autour du site `site` (origine du repère local). Les appareils stationnés sont
/// posés par `airfield_view`.
pub fn poser(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    ts: &TerrainSeed,
    site: Point,
    fiche: &Fiche,
) {
    let local = |q: Point| crate::monde_stream::local_site(site, q.0, q.1);
    // La surface affichée, pas le relief exact : sinon ce qui est à fleur d'herbe s'enterre.
    let sol = |p: Point| crate::terrain::hauteur_maillage(&*ts.ground, p.0, p.1);
    let poser_a = |commands: &mut Commands,
                   mesh: Handle<Mesh>,
                   mat: Handle<StandardMaterial>,
                   rotation: Quat,
                   pos: DVec3| {
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_rotation(rotation),
            AirfieldProp { local_pos: pos },
        ));
    };

    // Balises : dalles blanches à fleur d'herbe, couchées sur la pente.
    let blanc = matiere(materials, Color::srgb(0.90, 0.90, 0.88), 0.85, 0.0);
    for b in &fiche.balises {
        let c = local(b.p);
        let r = b.cap.to_radians();
        let (ue, un) = (r.sin(), r.cos());
        let h = b.long * 0.5;
        let z0 = sol((c.0 - ue * h, c.1 - un * h));
        let z1 = sol((c.0 + ue * h, c.1 + un * h));
        let pente = (z1 - z0).atan2(b.long) as f32;
        poser_a(
            commands,
            meshes.add(Cuboid::new(b.large as f32, 0.08, b.long as f32)),
            blanc.clone(),
            Quat::from_rotation_y(-r as f32) * Quat::from_rotation_x(pente),
            DVec3::new(c.0, c.1, 0.5 * (z0 + z1) + 0.03),
        );
    }

    // Balises rondes des voies de circulation : un plot jaune à tête blanche sur sa collerette.
    if !fiche.balises_rondes.is_empty() {
        let jaune = matiere(materials, Color::srgb(0.95, 0.74, 0.05), 0.6, 0.0);
        let collerette = meshes.add(Cylinder::new(0.24, 0.03));
        let plot = meshes.add(ConicalFrustum {
            radius_top: 0.07,
            radius_bottom: 0.15,
            height: 0.20,
        });
        let tete = meshes.add(Cylinder::new(0.075, 0.07));
        for b in &fiche.balises_rondes {
            let c = local(*b);
            let z = sol(c);
            for (mesh, mat, h) in [
                (&collerette, &blanc, 0.02),
                (&plot, &jaune, 0.13),
                (&tete, &blanc, 0.265),
            ] {
                poser_a(
                    commands,
                    mesh.clone(),
                    mat.clone(),
                    Quat::IDENTITY,
                    DVec3::new(c.0, c.1, z + h),
                );
            }
        }
    }

    // Lignes peintes, découpées pour suivre le sol.
    for (a, b, largeur) in &fiche.lignes {
        let (a, b) = (local(*a), local(*b));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let n = (dx.hypot(dy) / 1.5).ceil().max(1.0) as usize;
        let cap = dx.atan2(dy);
        let troncon = meshes.add(Cuboid::new(
            *largeur as f32,
            0.02,
            (dx.hypot(dy) / n as f64) as f32,
        ));
        for k in 0..n {
            let f = (k as f64 + 0.5) / n as f64;
            let c = (a.0 + dx * f, a.1 + dy * f);
            poser_a(
                commands,
                troncon.clone(),
                blanc.clone(),
                Quat::from_rotation_y(-cap as f32),
                DVec3::new(c.0, c.1, sol(c) + 0.02),
            );
        }
    }

    // Aires peintes en jaune (point de ravitaillement) : en éventail autour de leur centre, à fleur du sol.
    for (_, contour) in fiche.aires.iter().filter(|a| a.0 == "jaune") {
        let pts: Vec<Point> = contour.iter().map(|&p| local(p)).collect();
        let n = pts.len() as f64;
        let centre = (
            pts.iter().map(|p| p.0).sum::<f64>() / n,
            pts.iter().map(|p| p.1).sum::<f64>() / n,
        );
        let z0 = sol(centre);
        let rel = |p: Point| {
            Vec3::new(
                (p.0 - centre.0) as f32,
                (sol(p) - z0) as f32,
                -(p.1 - centre.1) as f32,
            )
        };
        let mut forme = Forme::default();
        for i in 0..pts.len() {
            let (p, q) = (rel(pts[i]), rel(pts[(i + 1) % pts.len()]));
            let c = rel(centre);
            // Toujours visible d'en haut, quel que soit le sens du contour.
            if (p - c).cross(q - c).y >= 0.0 {
                forme.triangle(c, p, q);
            } else {
                forme.triangle(c, q, p);
            }
        }
        let mat = matiere(materials, Color::srgb(0.86, 0.66, 0.16), 0.85, 0.0);
        poser_a(
            commands,
            meshes.add(forme.maillage()),
            mat,
            Quat::IDENTITY,
            DVec3::new(centre.0, centre.1, z0 + 0.025),
        );
    }

    // Manche à air : mât, et manche que `airfield_view::update` oriente au vent.
    if let Some(m) = fiche.manche_a_air {
        let c = local(m);
        let z = sol(c);
        let mat = matiere(materials, Color::srgb(0.90, 0.90, 0.92), 0.4, 0.3);
        poser_a(
            commands,
            meshes.add(Cylinder::new(0.08, 6.5)),
            mat,
            Quat::IDENTITY,
            DVec3::new(c.0, c.1, z + 3.25),
        );
        let orange = materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.38, 0.04),
            perceptual_roughness: 0.75,
            cull_mode: None,
            double_sided: true,
            ..default()
        });
        commands.spawn((
            Mesh3d(meshes.add(Cone::new(0.42, 2.6))),
            MeshMaterial3d(orange),
            Transform::default(),
            WindsockPivot {
                local_pos: DVec3::new(c.0, c.1, z + 6.3),
            },
        ));
    }

    let tole = fabriquer_tole(images);
    let acier = matiere(materials, Color::srgb(0.24, 0.26, 0.29), 0.5, 0.5);
    let jour = matiere(materials, Color::srgb(0.62, 0.70, 0.76), 0.2, 0.1);
    let beton = matiere(materials, Color::srgb(0.48, 0.47, 0.45), 0.92, 0.0);
    for h in &fiche.hangars {
        let coins = h.coins.map(local);
        let centre = (
            coins.iter().map(|c| c.0).sum::<f64>() / 4.0,
            coins.iter().map(|c| c.1).sum::<f64>() / 4.0,
        );
        let base = coins.iter().map(|&c| sol(c)).fold(f64::MAX, f64::min);
        let relatifs = coins.map(|c| (c.0 - centre.0, c.1 - centre.1));
        let [r, g, b] = h.toit;
        let clair = (u32::from(r) + u32::from(g) + u32::from(b)) / 3 > 165;
        let pieces = batir_hangar(relatifs, h.hauteur as f32, h.portes, clair);
        let toit = matiere_tole(materials, &tole, Color::srgb_u8(r, g, b));
        // Bardage : tôle grise, à peine teintée comme le toit.
        let teinte = |x: u8| (0.62 + 0.18 * f32::from(x) / 255.0).min(1.0);
        let bardage = matiere_tole(
            materials,
            &tole,
            Color::srgb(teinte(r), teinte(g), teinte(b)),
        );
        let porte = matiere_tole(materials, &tole, Color::srgb(0.38, 0.45, 0.53));
        for (forme, mat) in [
            (pieces.bardage, bardage),
            (pieces.toit, toit),
            (pieces.portes, porte),
            (pieces.acier, acier.clone()),
            (pieces.jour, jour.clone()),
            (pieces.dalle, beton.clone()),
        ] {
            if forme.i.is_empty() {
                continue;
            }
            let mut mesh = forme.maillage();
            if let Err(e) = mesh.generate_tangents() {
                eprintln!("relief de la tôle indisponible : {e}");
            }
            poser_a(
                commands,
                meshes.add(mesh),
                mat,
                Quat::IDENTITY,
                DVec3::new(centre.0, centre.1, base),
            );
        }
    }

    if let Some(r) = &fiche.radome {
        let c = local(r.p);
        let z = sol(c);
        let (haut, rayon) = (r.hauteur as f32, r.rayon as f32);
        let fut = haut - rayon * 0.8;
        let coque = matiere(materials, Color::srgb(0.93, 0.93, 0.92), 0.45, 0.0);
        let mur = matiere(materials, Color::srgb(0.72, 0.71, 0.68), 0.85, 0.0);
        poser_a(
            commands,
            meshes.add(Cylinder::new(rayon * 0.6, fut)),
            mur,
            Quat::IDENTITY,
            DVec3::new(c.0, c.1, z + f64::from(fut * 0.5)),
        );
        poser_a(
            commands,
            meshes.add(Cylinder::new(rayon * 0.95, 0.3)),
            acier.clone(),
            Quat::IDENTITY,
            DVec3::new(c.0, c.1, z + f64::from(fut)),
        );
        // Facettes planes, comme les panneaux d'un vrai radôme.
        let mut sphere = Sphere::new(rayon)
            .mesh()
            .ico(2)
            .unwrap_or_else(|_| Sphere::new(rayon).mesh().build());
        sphere.duplicate_vertices();
        sphere.compute_flat_normals();
        poser_a(
            commands,
            meshes.add(sphere),
            coque,
            Quat::IDENTITY,
            DVec3::new(c.0, c.1, z + f64::from(haut)),
        );
        // Clôture de l'enclos technique.
        let mut cloture = Forme::default();
        let demi = rayon * 2.4;
        for s in [-1.0f32, 1.0] {
            for k in 0..=6 {
                let f = -1.0 + k as f32 / 3.0;
                for q in [
                    Vec3::new(f * demi, 0.9, s * demi),
                    Vec3::new(s * demi, 0.9, f * demi),
                ] {
                    cloture.boite(q, Vec3::X * 0.05, Vec3::Y * 0.9, Vec3::Z * 0.05);
                }
            }
            for y in [0.9f32, 1.7] {
                cloture.boite(
                    Vec3::new(0.0, y, s * demi),
                    Vec3::X * demi,
                    Vec3::Y * 0.03,
                    Vec3::Z * 0.03,
                );
                cloture.boite(
                    Vec3::new(s * demi, y, 0.0),
                    Vec3::Z * -demi,
                    Vec3::Y * 0.03,
                    Vec3::X * 0.03,
                );
            }
        }
        poser_a(
            commands,
            meshes.add(cloture.maillage()),
            acier,
            Quat::IDENTITY,
            DVec3::new(c.0, c.1, z),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LFAS: &str = include_str!("../../../assets/aerodromes/LFAS.json");

    #[test]
    fn la_fiche_de_falaise_est_complete() {
        let f = lire(LFAS).expect("fiche lisible");
        assert_eq!(f.hangars.len(), 8);
        assert_eq!(f.stationnement.len(), 5);
        assert_eq!(f.balises.len(), 25);
        assert_eq!((f.remorques.len(), f.voitures.len()), (3, 4));
        assert!(f.pompe.is_some());
        assert!(f.manche_a_air.is_some() && f.radome.is_some());
        let (a, b, largeur) = f.piste.expect("piste");
        let long = crate::monde_stream::local_site(a, b.0, b.1);
        assert!((long.0.hypot(long.1) - 848.0).abs() < 3.0, "{long:?}");
        assert_eq!(largeur, 100.0);
    }

    #[test]
    fn un_hangar_couvre_son_emprise_et_pas_la_bande() {
        let f = lire(LFAS).unwrap();
        let site = (48.9272, -0.1447);
        let h = &f.hangars[0];
        let c = h
            .coins
            .iter()
            .fold((0.0, 0.0), |s, q| (s.0 + q.0, s.1 + q.1));
        let centre = crate::monde_stream::local_site(site, c.0 / 4.0, c.1 / 4.0);
        let sol = f.couvert(site);
        assert!(sol.contient(centre));
        assert!(!sol.contient((0.0, 0.0)));
    }

    #[test]
    fn la_tole_d_un_hangar_est_brunie_au_pied() {
        assert!(salissure(0.0).x < 0.75);
        assert_eq!(salissure(2.0), Vec3::ONE);
        let p = batir_hangar(
            [(-10.0, -6.0), (10.0, -6.0), (10.0, 6.0), (-10.0, 6.0)],
            5.0,
            180.0,
            false,
        );
        for f in [&p.bardage, &p.toit, &p.portes] {
            assert_eq!(f.c.len(), f.p.len());
        }
        let au_pied = p
            .bardage
            .p
            .iter()
            .zip(&p.bardage.c)
            .filter(|(q, _)| q[1] < 0.0)
            .all(|(_, c)| c[0] < 0.8);
        assert!(au_pied);
    }

    #[test]
    fn les_faces_d_un_hangar_regardent_dehors() {
        let p = batir_hangar(
            [(-10.0, -6.0), (10.0, -6.0), (10.0, 6.0), (-10.0, 6.0)],
            5.0,
            180.0,
            true,
        );
        // Chaque face du toit et des plaques regarde vers le ciel.
        for f in [&p.toit, &p.jour] {
            assert!(f.n.iter().all(|n| n[1] > 0.3), "toit à l'envers");
        }
        // Un mur regarde dehors. Les coins, communs à deux murs, sont laissés de côté.
        for (q, n) in p.bardage.p.iter().zip(&p.bardage.n) {
            let (bout, long) = (q[0].abs() > 9.9, q[2].abs() > 5.9);
            if bout == long {
                continue;
            }
            let dehors = if long {
                n[2] * q[2].signum()
            } else {
                n[0] * q[0].signum()
            };
            assert!(dehors > 0.5, "mur à l'envers en {q:?}, normale {n:?}");
        }
        // Les portes regardent au sud (z positif en repère de rendu).
        let z = p.portes.p.iter().map(|q| q[2]).sum::<f32>() / p.portes.p.len() as f32;
        assert!(z > 5.9, "portes au mauvais mur : {z}");
    }

    #[test]
    fn un_code_de_terrain_douteux_n_ouvre_aucun_fichier() {
        assert!(charger("../x").is_none());
        assert!(charger("").is_none());
        assert!(charger("ZZZZ").is_none());
    }
}
