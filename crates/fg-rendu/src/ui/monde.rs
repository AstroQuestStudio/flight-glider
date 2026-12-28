//! Données et géométrie du globe terrestre (sans fenêtre, testables) : aérodromes du monde, recherche, regroupement,
//! WGS84 en f64, tuiles de la Terre et modèle de caméra orbitale.
//!
//! Sources :
//! - aérodromes : OurAirports (domaine public, <https://ourairports.com/data/>), repris dans
//!   `assets/carte/aerodromes_monde.csv` (grands, moyens et petits aérodromes ouverts ; héliports et terrains fermés exclus) ;
//! - ellipsoïde : WGS84 (a = 6 378 137 m, 1/f = 298,257223563).
//!
//! Toutes les positions sont calculées en f64 ; seules les sommets envoyés au GPU passent en f32.

use std::sync::OnceLock;

/// Demi-grand axe WGS84 (m).
pub const WGS84_A: f64 = 6_378_137.0;
/// Aplatissement WGS84.
pub const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// Première excentricité au carré.
pub const WGS84_E2: f64 = WGS84_F * (2.0 - WGS84_F);
/// Rayon moyen (km), pour les ordres de grandeur d'affichage.
pub const RAYON_KM: f64 = 6371.0088;

/// Position géocentrique (ECEF) en kilomètres d'un point (latitude et longitude géodésiques en degrés, hauteur en km).
pub fn ecef_km(lat_deg: f64, lon_deg: f64, h_km: f64) -> [f64; 3] {
    let (phi, lam) = (lat_deg.to_radians(), lon_deg.to_radians());
    let (sp, cp) = phi.sin_cos();
    let (sl, cl) = lam.sin_cos();
    let a = WGS84_A / 1000.0;
    let n = a / (1.0 - WGS84_E2 * sp * sp).sqrt();
    // Repère de rendu (main droite, y vers le nord) : x vers (0°, 0°), z vers 90° ouest.
    let x = (n + h_km) * cp * cl;
    let y = (n * (1.0 - WGS84_E2) + h_km) * sp;
    let z = -(n + h_km) * cp * sl;
    [x, y, z]
}

pub fn norme(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

pub fn unitaire(v: [f64; 3]) -> [f64; 3] {
    let n = norme(v).max(1e-300);
    [v[0] / n, v[1] / n, v[2] / n]
}

pub fn scalaire(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn vectoriel(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn soustraire(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn combiner(a: [f64; 3], ka: f64, b: [f64; 3], kb: f64) -> [f64; 3] {
    [
        a[0] * ka + b[0] * kb,
        a[1] * ka + b[1] * kb,
        a[2] * ka + b[2] * kb,
    ]
}

/// Distance orthodromique approchée (km, sphère de rayon moyen).
pub fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dl = (lon2 - lon1).to_radians();
    let a = ((p2 - p1) / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * RAYON_KM * a.sqrt().min(1.0).asin()
}

/// Le point est dans le cadre de la France métropolitaine et de la Corse (zone jouable pour un départ en vol).
pub fn en_france(lat: f64, lon: f64) -> bool {
    (41.2..=51.2).contains(&lat) && (-5.3..=9.8).contains(&lon)
}

/// Ramène une longitude dans ]-180, 180].
pub fn lon_normalisee(l: f64) -> f64 {
    let mut x = (l + 180.0).rem_euclid(360.0) - 180.0;
    if x <= -180.0 {
        x += 360.0;
    }
    x
}

// ---------------------------------------------------------------------------------------------------------------------
// Aérodromes
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Taille {
    Petit,
    Moyen,
    Grand,
}

#[derive(Clone, Debug)]
pub struct Aerodrome {
    pub ident: String,
    pub taille: Taille,
    pub nom: String,
    pub lat: f64,
    pub lon: f64,
    /// Altitude du terrain en pieds (OurAirports), `None` si inconnue.
    pub alt_ft: Option<i32>,
    pub pays: String,
    pub commune: String,
    pub iata: String,
    /// Position à la surface (ECEF, km), précalculée pour la projection.
    pub pos: [f64; 3],
}

impl Aerodrome {
    /// Terrain détaillé (IGN : relief 5 m, photos à 0,5 m, bâti), en France. Ailleurs : relief et satellite mondiaux
    /// (`monde_stream`). Tous les terrains sont jouables.
    pub fn detaille(&self) -> bool {
        self.pays == "FR"
    }

    pub fn alt_m(&self) -> Option<f64> {
        self.alt_ft.map(|f| f as f64 * 0.3048)
    }
}

/// Base mondiale des aérodromes.
pub struct Base {
    pub liste: Vec<Aerodrome>,
    /// Texte de recherche normalisé de chaque aérodrome (identifiant, IATA, nom, commune).
    cles: Vec<String>,
}

static BASE: OnceLock<Base> = OnceLock::new();

const CSV_MONDE: &str = include_str!("../../../../assets/carte/aerodromes_monde.csv");

pub fn base() -> &'static Base {
    BASE.get_or_init(|| Base::depuis_csv(CSV_MONDE))
}

/// Découpe une ligne CSV (guillemets doublés acceptés).
pub fn champs_csv(ligne: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut guillemets = false;
    let mut it = ligne.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if guillemets && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => guillemets = !guillemets,
            ',' if !guillemets => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// Minuscules sans accents, pour la recherche.
pub fn normaliser(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            '-' | '\'' | '’' => ' ',
            c => c,
        })
        .collect()
}

impl Base {
    pub fn depuis_csv(csv: &str) -> Self {
        let mut liste = Vec::new();
        for (i, ligne) in csv.lines().enumerate() {
            if i == 0 || ligne.is_empty() {
                continue;
            }
            let c = champs_csv(ligne);
            if c.len() < 9 {
                continue;
            }
            let (Ok(lat), Ok(lon)) = (c[3].parse::<f64>(), c[4].parse::<f64>()) else {
                continue;
            };
            let taille = match c[1].as_str() {
                "L" => Taille::Grand,
                "M" => Taille::Moyen,
                _ => Taille::Petit,
            };
            let pos = ecef_km(lat, lon, 0.0);
            liste.push(Aerodrome {
                ident: c[0].clone(),
                taille,
                nom: c[2].clone(),
                lat,
                lon,
                alt_ft: c[5].parse().ok(),
                pays: c[6].clone(),
                commune: c[7].clone(),
                iata: c[8].clone(),
                pos,
            });
        }
        let cles = liste
            .iter()
            .map(|a| normaliser(&format!("{} {} {} {}", a.ident, a.iata, a.nom, a.commune)))
            .collect();
        Self { liste, cles }
    }

    pub fn trouver(&self, ident: &str) -> Option<usize> {
        self.liste
            .iter()
            .position(|a| a.ident.eq_ignore_ascii_case(ident))
    }

    /// Recherche par nom, commune, code OACI ou IATA. Classement : code exact, code préfixe, nom qui commence par la
    /// requête, puis les autres ; à égalité, les terrains français puis les plus grands passent devant.
    pub fn chercher(&self, requete: &str, max: usize) -> Vec<usize> {
        let q = normaliser(requete.trim());
        if q.chars().count() < 2 {
            return Vec::new();
        }
        let mots: Vec<&str> = q.split_whitespace().collect();
        let mut trouves: Vec<(u32, usize)> = Vec::new();
        for (i, cle) in self.cles.iter().enumerate() {
            if !mots.iter().all(|m| cle.contains(m)) {
                continue;
            }
            let a = &self.liste[i];
            let id = normaliser(&a.ident);
            let iata = normaliser(&a.iata);
            let rang = if id == q || (!iata.is_empty() && iata == q) {
                0
            } else if id.starts_with(&q) {
                1
            } else if normaliser(&a.nom).starts_with(&q) || normaliser(&a.commune).starts_with(&q) {
                2
            } else {
                3
            };
            let bonus = (if a.detaille() { 0 } else { 3 }) + (2 - a.taille as u32);
            trouves.push((rang * 10 + bonus, i));
        }
        trouves.sort_by_key(|(r, i)| (*r, *i));
        trouves.into_iter().take(max).map(|(_, i)| i).collect()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Caméra orbitale
// ---------------------------------------------------------------------------------------------------------------------

pub const FOV_VERTICAL: f64 = 0.7;
/// Altitude minimale de la caméra au-dessus du sol (km) : on voit l'aérodrome.
pub const ALT_MIN_KM: f64 = 1.2;
/// Altitude maximale (km) : la Terre entière dans le cadre.
pub const ALT_MAX_KM: f64 = 22_000.0;

/// Vue du globe : le point visé (sous la caméra), l'altitude et le cap.
#[derive(Clone, Copy, Debug)]
pub struct Vue {
    pub lat: f64,
    pub lon: f64,
    pub alt_km: f64,
    /// Cap de la caméra en degrés (0 = nord en haut de l'écran).
    pub cap: f64,
}

/// Repère de la caméra : position, vecteurs avant, droite, haut (ECEF, km), tous unitaires sauf la position.
#[derive(Clone, Copy, Debug)]
pub struct Repere {
    pub pos: [f64; 3],
    pub avant: [f64; 3],
    pub droite: [f64; 3],
    pub haut: [f64; 3],
}

/// Inclinaison de la caméra : de la vue verticale (haute altitude) à une vue oblique près du sol.
pub fn inclinaison(alt_km: f64) -> f64 {
    let t = ((alt_km.ln() - 1500.0_f64.ln()) / (8.0_f64.ln() - 1500.0_f64.ln())).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    t * 0.95
}

impl Vue {
    pub fn repere(&self) -> Repere {
        let cible = ecef_km(self.lat, self.lon, 0.0);
        let phi = self.lat.to_radians();
        let lam = self.lon.to_radians();
        // Normale géodésique, est, nord (repère de rendu : y vers le pôle nord).
        let n = [phi.cos() * lam.cos(), phi.sin(), -phi.cos() * lam.sin()];
        let est = [-lam.sin(), 0.0, -lam.cos()];
        let nord = vectoriel(n, est);
        let cap = self.cap.to_radians();
        // Haut de l'écran sur le sol : le nord tourné du cap (vers l'est quand le cap augmente).
        let haut_sol = combiner(nord, cap.cos(), est, cap.sin());
        let p = inclinaison(self.alt_km);
        let dist = self.alt_km / p.cos();
        let pos = combiner(
            cible,
            1.0,
            combiner(n, p.cos() * dist, haut_sol, -p.sin() * dist),
            1.0,
        );
        let avant = unitaire(soustraire(cible, pos));
        let haut = unitaire(combiner(haut_sol, 1.0, avant, -scalaire(haut_sol, avant)));
        let droite = vectoriel(avant, haut);
        Repere {
            pos,
            avant,
            droite,
            haut,
        }
    }
}

/// Projection d'un point de l'espace sur l'écran (pixels logiques), ou `None` s'il est derrière la caméra.
pub fn projeter(r: &Repere, x: [f64; 3], largeur: f64, hauteur: f64) -> Option<(f64, f64)> {
    let v = soustraire(x, r.pos);
    let z = scalaire(v, r.avant);
    if z <= 1e-6 {
        return None;
    }
    let f = (hauteur / 2.0) / (FOV_VERTICAL / 2.0).tan();
    let sx = largeur / 2.0 + scalaire(v, r.droite) / z * f;
    let sy = hauteur / 2.0 - scalaire(v, r.haut) / z * f;
    Some((sx, sy))
}

/// Un point à la surface est visible depuis la caméra (pas derrière l'horizon).
pub fn visible(r: &Repere, x: [f64; 3]) -> bool {
    // Pour une sphère de rayon R centrée à l'origine : visible si x·pos > R².
    let rayon = norme(x);
    scalaire(x, r.pos) > rayon * rayon * 1.0004
}

/// Rayon de la ligne de vue de la souris : intersection avec la sphère de rayon moyen, en (lat, lon) géocentriques
/// converties en géodésiques. `None` si le pixel vise l'espace.
pub fn viser(r: &Repere, px: f64, py: f64, largeur: f64, hauteur: f64) -> Option<(f64, f64)> {
    let f = (hauteur / 2.0) / (FOV_VERTICAL / 2.0).tan();
    let dx = (px - largeur / 2.0) / f;
    let dy = -(py - hauteur / 2.0) / f;
    let d = unitaire([
        r.avant[0] + r.droite[0] * dx + r.haut[0] * dy,
        r.avant[1] + r.droite[1] * dx + r.haut[1] * dy,
        r.avant[2] + r.droite[2] * dx + r.haut[2] * dy,
    ]);
    // Ellipsoïde WGS84 : on étire y pour se ramener à une sphère de rayon a.
    let k = 1.0 / (1.0 - WGS84_F);
    let (p0, d0) = ([r.pos[0], r.pos[1] * k, r.pos[2]], [d[0], d[1] * k, d[2]]);
    let a = WGS84_A / 1000.0;
    let b = scalaire(p0, d0);
    let aa = scalaire(d0, d0);
    let c = scalaire(p0, p0) - a * a;
    let disc = b * b - aa * c;
    if disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()) / aa;
    if t <= 0.0 {
        return None;
    }
    let p = combiner(r.pos, 1.0, d, t);
    Some(lat_lon_depuis_ecef(p))
}

/// Ramène une direction (depuis le centre) sur la surface de l'ellipsoïde WGS84 (km).
pub fn sur_ellipsoide(dir: [f64; 3]) -> [f64; 3] {
    let a = WGS84_A / 1000.0;
    let b = a * (1.0 - WGS84_F);
    let q = (dir[0] * dir[0] + dir[2] * dir[2]) / (a * a) + dir[1] * dir[1] / (b * b);
    let k = 1.0 / q.sqrt();
    [dir[0] * k, dir[1] * k, dir[2] * k]
}

/// Latitude et longitude géodésiques d'un point ECEF (itération de Bowring, quelques passes).
pub fn lat_lon_depuis_ecef(p: [f64; 3]) -> (f64, f64) {
    let lon = (-p[2]).atan2(p[0]).to_degrees();
    let rho = (p[0] * p[0] + p[2] * p[2]).sqrt();
    let mut phi = p[1].atan2(rho * (1.0 - WGS84_E2));
    let a = WGS84_A / 1000.0;
    for _ in 0..4 {
        let s = phi.sin();
        let n = a / (1.0 - WGS84_E2 * s * s).sqrt();
        phi = (p[1] + WGS84_E2 * n * s).atan2(rho);
    }
    (phi.to_degrees(), lon)
}

/// Altitude de la caméra sur un aérodrome choisi. Plus bas, la texture du globe (fond monde basse définition) n'est plus
/// qu'un flou : on garde la région reconnaissable autour du terrain.
pub const ALT_AERODROME_KM: f64 = 900.0;

/// Interpole une vue le long de l'arc de grand cercle, avec un « hop » d'altitude (on s'éloigne puis on se rapproche).
pub fn interpoler(de: &Vue, vers: &Vue, t: f64) -> Vue {
    let t = t.clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    let a = unitaire(ecef_km(de.lat, de.lon, 0.0));
    let b = unitaire(ecef_km(vers.lat, vers.lon, 0.0));
    let cos = scalaire(a, b).clamp(-1.0, 1.0);
    let om = cos.acos();
    let p = if om < 1e-9 {
        b
    } else {
        let (sa, sb) = (((1.0 - s) * om).sin() / om.sin(), (s * om).sin() / om.sin());
        unitaire(combiner(a, sa, b, sb))
    };
    let (lat, lon) = lat_lon_depuis_ecef(sur_ellipsoide(p));
    let mi = de.alt_km.ln() * (1.0 - s) + vers.alt_km.ln() * s;
    // Bosse d'altitude proportionnelle à la distance parcourue : on voit passer les continents.
    let dist = om * RAYON_KM;
    let bosse = (dist * 0.5).clamp(0.0, 9000.0) * (std::f64::consts::PI * t).sin();
    let alt = (mi.exp() + bosse).clamp(ALT_MIN_KM, ALT_MAX_KM);
    Vue {
        lat,
        lon,
        alt_km: alt,
        cap: de.cap + (vers.cap - de.cap) * s,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Tuiles
// ---------------------------------------------------------------------------------------------------------------------

/// Tuile de la Terre : niveau z (2^(z+1) colonnes sur 360°, 2^z lignes sur 180°), colonne x, ligne y (0 = nord).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tuile {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl Tuile {
    pub fn taille_deg(&self) -> f64 {
        180.0 / (1u64 << self.z) as f64
    }

    /// (lat_sud, lat_nord, lon_ouest, lon_est) en degrés.
    pub fn bornes(&self) -> (f64, f64, f64, f64) {
        let t = self.taille_deg();
        let nord = 90.0 - self.y as f64 * t;
        let ouest = -180.0 + self.x as f64 * t;
        (nord - t, nord, ouest, ouest + t)
    }

    pub fn centre(&self) -> (f64, f64) {
        let (s, n, o, e) = self.bornes();
        ((s + n) / 2.0, (o + e) / 2.0)
    }

    pub fn enfants(&self) -> [Tuile; 4] {
        let (z, x, y) = (self.z + 1, self.x * 2, self.y * 2);
        [
            Tuile { z, x, y },
            Tuile { z, x: x + 1, y },
            Tuile { z, x, y: y + 1 },
            Tuile {
                z,
                x: x + 1,
                y: y + 1,
            },
        ]
    }
}

/// Niveau maximal de subdivision (tuile de 0,044° ≈ 4,9 km de côté).
pub const NIVEAU_MAX: u8 = 12;

/// Choisit les tuiles à afficher pour une caméra : on subdivise tant que la tuile est proche de la caméra par rapport
/// à sa taille, et on écarte celles qui sont derrière l'horizon.
pub fn choisir_tuiles(r: &Repere) -> Vec<Tuile> {
    let mut sortie = Vec::new();
    for x in 0..2 {
        descendre(Tuile { z: 0, x, y: 0 }, r, &mut sortie);
    }
    sortie
}

fn descendre(t: Tuile, r: &Repere, sortie: &mut Vec<Tuile>) {
    let (lat, lon) = t.centre();
    let c = ecef_km(lat, lon, 0.0);
    let cd = unitaire(c);
    let cam = norme(r.pos);
    let pd = unitaire(r.pos);
    // Horizon : angle entre la normale du centre et la direction de la caméra.
    let angle = scalaire(cd, pd).clamp(-1.0, 1.0).acos();
    let demi = (t.taille_deg() * 0.75).to_radians();
    let horizon = (RAYON_KM / cam).clamp(-1.0, 1.0).acos();
    if angle - demi > horizon + 0.02 {
        return;
    }
    // Taille de la tuile (km) et distance au centre.
    let cote = t.taille_deg().to_radians() * RAYON_KM;
    let d = norme(soustraire(c, r.pos));
    if t.z < NIVEAU_MAX && (d < cote * 2.2 || t.z < 2) {
        for e in t.enfants() {
            descendre(e, r, sortie);
        }
    } else {
        sortie.push(t);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Regroupement des marqueurs
// ---------------------------------------------------------------------------------------------------------------------

/// Un marqueur à l'écran : un aérodrome seul, ou un groupe.
#[derive(Clone, Debug)]
pub enum Marqueur {
    Seul {
        idx: usize,
        x: f32,
        y: f32,
    },
    Groupe {
        n: usize,
        lat: f64,
        lon: f64,
        x: f32,
        y: f32,
    },
    /// Point de départ en vol (ajouté par l'appelant).
    Depart {
        x: f32,
        y: f32,
    },
}

/// Taille minimale des aérodromes affichés selon l'altitude de la caméra.
pub fn taille_min(alt_km: f64) -> Taille {
    if alt_km > 3500.0 {
        Taille::Grand
    } else if alt_km > 900.0 {
        Taille::Moyen
    } else {
        Taille::Petit
    }
}

/// Calcule les marqueurs visibles : filtre par taille et visibilité, projette, regroupe par cellules d'écran.
/// Les terrains français sont toujours affichés dès que l'altitude descend sous 6 000 km.
pub fn marqueurs(
    base: &Base,
    r: &Repere,
    alt_km: f64,
    largeur: f64,
    hauteur: f64,
    cellule: f64,
    max: usize,
) -> Vec<Marqueur> {
    use std::collections::HashMap;
    let mini = taille_min(alt_km);
    let mut cellules: HashMap<(i32, i32), (usize, f64, f64, f64, f64, f64)> = HashMap::new();
    // (n, somme x, somme y, somme dir x, y, z) ; l'indice du premier terrain est conservé à part.
    let mut premier: HashMap<(i32, i32), usize> = HashMap::new();
    let marge = 40.0;
    for (i, a) in base.liste.iter().enumerate() {
        let affiche = a.taille >= mini || (a.detaille() && alt_km < 6000.0);
        if !affiche || !visible(r, a.pos) {
            continue;
        }
        let Some((x, y)) = projeter(r, a.pos, largeur, hauteur) else {
            continue;
        };
        if x < -marge || y < -marge || x > largeur + marge || y > hauteur + marge {
            continue;
        }
        let cle = ((x / cellule).floor() as i32, (y / cellule).floor() as i32);
        let e = cellules.entry(cle).or_insert((0, 0.0, 0.0, 0.0, 0.0, 0.0));
        e.0 += 1;
        e.1 += x;
        e.2 += y;
        e.3 += a.lat;
        e.4 += a.lon;
        premier
            .entry(cle)
            .and_modify(|p| {
                // Dans une cellule, le plus important (français, puis le plus grand) représente le groupe.
                let b = &base.liste[*p];
                if (a.detaille(), a.taille) > (b.detaille(), b.taille) {
                    *p = i;
                }
            })
            .or_insert(i);
    }
    let mut v: Vec<Marqueur> = cellules
        .into_iter()
        .map(|(cle, (n, sx, sy, la, lo, _))| {
            let (x, y) = ((sx / n as f64) as f32, (sy / n as f64) as f32);
            if n == 1 {
                Marqueur::Seul {
                    idx: premier[&cle],
                    x,
                    y,
                }
            } else {
                Marqueur::Groupe {
                    n,
                    lat: la / n as f64,
                    lon: lo / n as f64,
                    x,
                    y,
                }
            }
        })
        .collect();
    // Stabilité : ordre déterministe, puis plafond (les groupes les plus gros d'abord).
    v.sort_by(|a, b| {
        let cle = |m: &Marqueur| match m {
            Marqueur::Seul { idx, .. } => (0usize, *idx),
            Marqueur::Groupe { n, .. } => (usize::MAX - *n, 0),
            Marqueur::Depart { .. } => (0, 0),
        };
        cle(a).cmp(&cle(b))
    });
    v.truncate(max);
    v
}

// ---------------------------------------------------------------------------------------------------------------------
// Essais
// ---------------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecef_wgs84_aux_points_remarquables() {
        let eq = ecef_km(0.0, 0.0, 0.0);
        assert!((eq[0] - 6378.137).abs() < 1e-6 && eq[1].abs() < 1e-9);
        let pole = ecef_km(90.0, 0.0, 0.0);
        // Demi-petit axe WGS84 : 6 356 752,314 m.
        assert!((pole[1] - 6_356.752_314).abs() < 1e-3, "{pole:?}");
    }

    #[test]
    fn aller_retour_ecef() {
        for (la, lo) in [(44.06, 5.99), (-33.9, 151.2), (78.2, -15.6), (0.0, 179.9)] {
            let (a, b) = lat_lon_depuis_ecef(ecef_km(la, lo, 0.0));
            assert!(
                (a - la).abs() < 1e-7 && (b - lo).abs() < 1e-7,
                "{la} {lo} -> {a} {b}"
            );
        }
    }

    #[test]
    fn la_base_contient_les_aerodromes_du_monde() {
        let b = base();
        assert!(b.liste.len() > 40_000);
        let i = b.trouver("LFMX").expect("Saint-Auban");
        assert!(b.liste[i].detaille());
        let k = b.trouver("KJFK").expect("JFK");
        assert!(!b.liste[k].detaille());
    }

    #[test]
    fn recherche_par_code_et_par_nom() {
        let b = base();
        let r = b.chercher("lfmx", 5);
        assert_eq!(b.liste[r[0]].ident, "LFMX");
        let r = b.chercher("saint auban", 5);
        assert!(r.iter().any(|&i| b.liste[i].ident == "LFMX"));
        let r = b.chercher("Château-Arnoux", 5);
        assert!(r.iter().any(|&i| b.liste[i].ident == "LFMX"));
        assert!(b.chercher("x", 5).is_empty());
    }

    #[test]
    fn csv_avec_guillemets() {
        let c = champs_csv("A,\"Nom, avec virgule\",\"dit \"\"x\"\"\",");
        assert_eq!(c, vec!["A", "Nom, avec virgule", "dit \"x\"", ""]);
    }

    #[test]
    fn la_camera_regarde_le_point_vise() {
        let v = Vue {
            lat: 44.0,
            lon: 6.0,
            alt_km: 3000.0,
            cap: 0.0,
        };
        let r = v.repere();
        let cible = ecef_km(44.0, 6.0, 0.0);
        let (x, y) = projeter(&r, cible, 1920.0, 1080.0).unwrap();
        assert!(
            (x - 960.0).abs() < 1.0 && (y - 540.0).abs() < 1.0,
            "{x} {y}"
        );
        let (la, lo) = viser(&r, 960.0, 540.0, 1920.0, 1080.0).unwrap();
        assert!(
            (la - 44.0).abs() < 0.2 && (lo - 6.0).abs() < 0.2,
            "{la} {lo}"
        );
        // Le nord est en haut de l'écran.
        let nord = ecef_km(46.0, 6.0, 0.0);
        let (_, yn) = projeter(&r, nord, 1920.0, 1080.0).unwrap();
        assert!(yn < 540.0);
    }

    #[test]
    fn horizon_et_visibilite() {
        let v = Vue {
            lat: 0.0,
            lon: 0.0,
            alt_km: 10_000.0,
            cap: 0.0,
        };
        let r = v.repere();
        assert!(visible(&r, ecef_km(0.0, 0.0, 0.0)));
        assert!(!visible(&r, ecef_km(0.0, 180.0, 0.0)));
    }

    #[test]
    fn les_tuiles_se_raffinent_pres_du_sol() {
        let loin = Vue {
            lat: 44.0,
            lon: 6.0,
            alt_km: 20_000.0,
            cap: 0.0,
        };
        let pres = Vue {
            alt_km: 3.0,
            ..loin
        };
        let a = choisir_tuiles(&loin.repere());
        let b = choisir_tuiles(&pres.repere());
        let zmax = |v: &[Tuile]| v.iter().map(|t| t.z).max().unwrap();
        assert!(zmax(&a) < zmax(&b));
        assert!(b.len() < 400, "{} tuiles", b.len());
        assert!(a.len() < 400, "{} tuiles", a.len());
        assert_eq!(zmax(&b), NIVEAU_MAX);
    }

    #[test]
    fn les_marqueurs_se_regroupent_de_loin_et_se_separent_de_pres() {
        let b = base();
        let loin = Vue {
            lat: 46.0,
            lon: 2.0,
            alt_km: 1500.0,
            cap: 0.0,
        };
        let pres = Vue {
            alt_km: 60.0,
            lat: 44.06,
            lon: 5.99,
            cap: 0.0,
        };
        let ml = marqueurs(b, &loin.repere(), 1500.0, 1920.0, 1080.0, 56.0, 400);
        let mp = marqueurs(b, &pres.repere(), 60.0, 1920.0, 1080.0, 56.0, 400);
        assert!(ml.iter().any(|m| matches!(m, Marqueur::Groupe { .. })));
        assert!(mp.iter().any(|m| matches!(m, Marqueur::Seul { .. })));
    }

    #[test]
    fn vol_de_camera_arrive_a_destination() {
        let a = Vue {
            lat: 44.0,
            lon: 6.0,
            alt_km: 6000.0,
            cap: 0.0,
        };
        let b = Vue {
            lat: -33.9,
            lon: 151.2,
            alt_km: 4.0,
            cap: 0.0,
        };
        let fin = interpoler(&a, &b, 1.0);
        assert!((fin.lat - b.lat).abs() < 1e-6 && (fin.lon - b.lon).abs() < 1e-6);
        assert!((fin.alt_km - 4.0).abs() < 1e-6);
        let milieu = interpoler(&a, &b, 0.5);
        assert!(milieu.alt_km > 4000.0);
    }
}
