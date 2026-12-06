//! Carte de France du menu : contour, aérodromes, projection et triangulation (sans fenêtre, testable).
//!
//! Sources : contour = tracés IGN Admin Express 2018 simplifiés (dépôt `gregoiredavid/france-geojson`, Licence ouverte
//! Etalab), repris dans `assets/carte/france_contour.txt` ; aérodromes = OurAirports (domaine public), repris dans
//! `assets/carte/aerodromes.csv`. La liste des sites est un choix de l'équipe, **NON VÉRIFIÉ** par la FFVP.

use bevy::math::Vec2;

pub const CONTOUR: &str = include_str!("../../../assets/carte/france_contour.txt");
pub const AERODROMES: &str = include_str!("../../../assets/carte/aerodromes.csv");

/// Un anneau du contour : points (longitude, latitude) en degrés.
#[allow(dead_code)] // le nom est lu par les tests
pub struct Ring {
    pub name: String,
    pub pts: Vec<(f64, f64)>,
}

/// Région vélivole française pour le filtrage et les packs de cache locaux (jusqu'à 80 Go).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    Toutes,
    AlpesNord,
    AlpesSud,
    Pyrenees,
    MassifCentral,
    JuraVosges,
    OuestNord,
    Corse,
}

impl Region {
    pub const FILTERS: [Region; 8] = [
        Region::Toutes,
        Region::AlpesNord,
        Region::AlpesSud,
        Region::Pyrenees,
        Region::MassifCentral,
        Region::JuraVosges,
        Region::OuestNord,
        Region::Corse,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Region::Toutes => "Toute la France",
            Region::AlpesNord => "Alpes du Nord",
            Region::AlpesSud => "Alpes du Sud",
            Region::Pyrenees => "Pyrénées & S-O",
            Region::MassifCentral => "Massif Central",
            Region::JuraVosges => "Jura & Vosges",
            Region::OuestNord => "Ouest & Nord",
            Region::Corse => "Corse",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Region::Toutes => "Toutes",
            Region::AlpesNord => "Alpes N",
            Region::AlpesSud => "Alpes S",
            Region::Pyrenees => "Pyrénées",
            Region::MassifCentral => "M. Central",
            Region::JuraVosges => "Jura/Vosges",
            Region::OuestNord => "Ouest/Nord",
            Region::Corse => "Corse",
        }
    }

    pub fn from_lat_lon(lat: f64, lon: f64) -> Self {
        if lon > 8.2 && lat < 43.2 {
            return Region::Corse;
        }
        if lat < 44.8 && lon < 2.8 {
            return Region::Pyrenees;
        }
        if lon >= 5.2 && lat >= 45.0 && lat < 46.15 {
            return Region::AlpesNord;
        }
        if lon >= 5.2 && lat < 45.0 {
            return Region::AlpesSud;
        }
        if lon >= 5.1 && lat >= 46.15 {
            return Region::JuraVosges;
        }
        if (2.2..5.2).contains(&lon) && (44.3..46.8).contains(&lat) {
            return Region::MassifCentral;
        }
        Region::OuestNord
    }
}

/// Un aérodrome de la carte.
#[derive(Clone, Debug)]
pub struct Site {
    pub name: String,
    pub ident: String,
    pub lat: f64,
    pub lon: f64,
}

impl Site {
    pub fn region(&self) -> Region {
        Region::from_lat_lon(self.lat, self.lon)
    }

    /// Nom court, sans les mots anglais de la source (« Airfield »…).
    pub fn short_name(&self) -> String {
        let mut n = self.name.as_str();
        for p in ["Aérodrome de la ", "Aérodrome de ", "Aérodrome d'"] {
            if let Some(r) = n.strip_prefix(p) {
                n = r;
            }
        }
        for s in [" Airfield", " Airport", " Airbase"] {
            if let Some(r) = n.strip_suffix(s) {
                n = r;
            }
        }
        n.to_string()
    }

    /// Tous les aérodromes de la carte de France sont jouables : Corbas via `data/mnt` local,
    /// les autres via streaming IGN en direct + cache local `data/cache/<ident>/`.
    pub fn playable(&self) -> bool {
        true
    }
}

/// Sites écartés de la carte : fermés dans la source (Angers-Avrillé) ou base militaire sans vol à voile connu (Romorantin).
const EXCLUS: [&str; 2] = ["FR-1254", "LFYR"];

pub fn parse_rings(text: &str) -> Vec<Ring> {
    let mut rings: Vec<Ring> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix("ANNEAU ") {
            rings.push(Ring {
                name: name.trim().to_string(),
                pts: Vec::new(),
            });
        } else if let Some(r) = rings.last_mut() {
            let mut it = line.split_whitespace().map(|v| v.parse::<f64>());
            if let (Some(Ok(lon)), Some(Ok(lat))) = (it.next(), it.next()) {
                r.pts.push((lon, lat));
            }
        }
    }
    rings
}

/// Lit `nom,ident,lat,lon,source_ligne` (le nom peut contenir une virgule : on lit les champs depuis la droite).
pub fn parse_sites(text: &str) -> Vec<Site> {
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let mut f = line.rsplitn(4, ',');
        let (_src, lon, lat, rest) = (f.next(), f.next(), f.next(), f.next());
        let (Some(lon), Some(lat), Some(rest)) = (lon, lat, rest) else {
            continue;
        };
        let Some((name, ident)) = rest.rsplit_once(',') else {
            continue;
        };
        let (Ok(lat), Ok(lon)) = (lat.trim().parse::<f64>(), lon.trim().parse::<f64>()) else {
            continue;
        };
        if EXCLUS.contains(&ident.trim()) {
            continue;
        }
        out.push(Site {
            name: name.trim().to_string(),
            ident: ident.trim().to_string(),
            lat,
            lon,
        });
    }
    out
}

/// Latitude de référence de la projection (centre de la France).
const LAT0: f64 = 46.5;

/// Projection équirectangulaire corrigée de la latitude : 1 unité = 1° de latitude (≈ 111 km), x vers l'est, y vers le nord.
pub fn project(lon: f64, lat: f64) -> Vec2 {
    Vec2::new(
        ((lon - 2.5) * LAT0.to_radians().cos()) as f32,
        (lat - LAT0) as f32,
    )
}

/// Rectangle englobant (min, max) des anneaux, dans les unités de [`project`].
pub fn bounds(rings: &[Ring]) -> (Vec2, Vec2) {
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    for r in rings {
        for &(lon, lat) in &r.pts {
            let p = project(lon, lat);
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    (lo, hi)
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

fn signed_area(p: &[Vec2]) -> f32 {
    0.5 * (0..p.len())
        .map(|i| cross(p[i], p[(i + 1) % p.len()]))
        .sum::<f32>()
}

fn in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    cross(b - a, p - a) >= 0.0 && cross(c - b, p - b) >= 0.0 && cross(a - c, p - c) >= 0.0
}

/// Triangulation par découpe d'oreilles d'un polygone simple (concave admis) ; renvoie des indices de triangles
/// (sens anti-horaire). Complexité quadratique, suffisante pour quelques centaines de points.
pub fn triangulate(poly: &[Vec2]) -> Vec<u32> {
    let n = poly.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area(poly) < 0.0 {
        idx.reverse();
    }
    let mut out = Vec::with_capacity(3 * (n - 2));
    while idx.len() > 3 {
        let m = idx.len();
        let mut ear = None;
        for i in 0..m {
            let (a, b, c) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            if cross(poly[b] - poly[a], poly[c] - poly[b]) <= 1e-9 {
                continue;
            }
            let free = idx.iter().all(|&j| {
                j == a || j == b || j == c || !in_triangle(poly[j], poly[a], poly[b], poly[c])
            });
            if free {
                ear = Some(i);
                break;
            }
        }
        // Polygone dégénéré (points alignés ou répétés) : on retire le sommet le plus plat pour avancer.
        let i = ear.unwrap_or_else(|| {
            (0..m)
                .min_by(|&x, &y| {
                    let f = |i: usize| {
                        let (a, b, c) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
                        cross(poly[b] - poly[a], poly[c] - poly[b]).abs()
                    };
                    f(x).total_cmp(&f(y))
                })
                .unwrap_or(0)
        });
        if ear.is_some() {
            out.extend([
                idx[(i + m - 1) % m] as u32,
                idx[i] as u32,
                idx[(i + 1) % m] as u32,
            ]);
        }
        idx.remove(i);
    }
    if idx.len() == 3 {
        out.extend(idx.iter().map(|&i| i as u32));
    }
    out
}

/// Cadrage de la carte dans un carré [0, 1]² (v vers le bas, comme l'écran).
#[derive(Clone, Copy, Debug)]
pub struct MapView {
    centre: Vec2,
    scale: f32,
}

impl MapView {
    /// Cadre tous les anneaux avec une marge de 5 %.
    pub fn fit(rings: &[Ring]) -> Self {
        let (lo, hi) = bounds(rings);
        let size = (hi - lo).max_element().max(1e-3);
        Self {
            centre: (lo + hi) * 0.5,
            scale: 0.90 / size,
        }
    }

    /// Position (u, v) dans le carré de la carte d'un point (longitude, latitude).
    pub fn unit_of(&self, lon: f64, lat: f64) -> Vec2 {
        let p = (project(lon, lat) - self.centre) * self.scale;
        Vec2::new(0.5 + p.x, 0.5 - p.y)
    }
}

/// Remplit un triangle (coordonnées en pixels) dans un masque carré de côté `n`, par balayage horizontal.
fn fill_triangle(mask: &mut [u8], n: usize, t: [Vec2; 3]) {
    let ymin = t.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let ymax = t.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let y0 = (ymin - 0.5).ceil().max(0.0) as usize;
    let y1 = ((ymax - 0.5).floor().max(-1.0) + 1.0).min(n as f32) as usize;
    for y in y0..y1 {
        let yc = y as f32 + 0.5;
        let (mut xa, mut xb) = (f32::MAX, f32::MIN);
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            if (p.y <= yc) != (q.y <= yc) {
                let x = p.x + (yc - p.y) / (q.y - p.y) * (q.x - p.x);
                xa = xa.min(x);
                xb = xb.max(x);
            }
        }
        if xa <= xb {
            let x0 = (xa - 0.5).ceil().max(0.0) as usize;
            let x1 = ((xb - 0.5).floor().max(-1.0) + 1.0).min(n as f32) as usize;
            if x0 < x1 {
                mask[y * n + x0..y * n + x1].fill(255);
            }
        }
    }
}

/// Érosion carrée de rayon `r` (deux passes séparables).
fn erode(mask: &[u8], n: usize, r: usize) -> Vec<u8> {
    let mut tmp = vec![0u8; n * n];
    for y in 0..n {
        for x in 0..n {
            let (a, b) = (x.saturating_sub(r), (x + r).min(n - 1));
            // Hors de la carte compte comme « vide » : le bord de l'image est un contour.
            let edge = x < r || x + r >= n;
            tmp[y * n + x] = if edge {
                0
            } else {
                (a..=b).map(|i| mask[y * n + i]).min().unwrap_or(0)
            };
        }
    }
    let mut out = vec![0u8; n * n];
    for y in 0..n {
        for x in 0..n {
            let edge = y < r || y + r >= n;
            out[y * n + x] = if edge {
                0
            } else {
                (y - r..=y + r).map(|j| tmp[j * n + x]).min().unwrap_or(0)
            };
        }
    }
    out
}

/// Rastérise la carte en RGBA8 (alpha droit, `size`² pixels) : fond du pays translucide, contour lumineux, anticrénelage 2×2.
pub fn rasterize(rings: &[Ring], view: &MapView, size: usize) -> Vec<u8> {
    let n = size * 2;
    let mut mask = vec![0u8; n * n];
    for r in rings {
        let px: Vec<Vec2> = r
            .pts
            .iter()
            .map(|&(lon, lat)| view.unit_of(lon, lat) * n as f32)
            .collect();
        let tri = triangulate(&px);
        for t in tri.chunks(3) {
            fill_triangle(
                &mut mask,
                n,
                [px[t[0] as usize], px[t[1] as usize], px[t[2] as usize]],
            );
        }
    }
    let inner = erode(&mask, n, 3);
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let (mut fill, mut border) = (0.0f32, 0.0f32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (2 * y + dy) * n + 2 * x + dx;
                fill += mask[i] as f32 / 255.0;
                border += (mask[i] as f32 - inner[i] as f32) / 255.0;
            }
            let (fill, border) = (fill / 4.0, border / 4.0);
            // Léger dégradé vertical du fond (plus clair au nord).
            let g = 1.0 - 0.35 * (y as f32 / size as f32);
            let cf = [0.10 * g, 0.30 * g, 0.42 * g];
            let cb = [0.62, 0.90, 1.0];
            let (af, ab) = (0.62 * fill, 0.95 * border);
            let a = ab + af * (1.0 - ab);
            if a > 0.0 {
                let o = (y * size + x) * 4;
                for c in 0..3 {
                    let v = (cb[c] * ab + cf[c] * af * (1.0 - ab)) / a;
                    out[o + c] = (v.clamp(0.0, 1.0) * 255.0) as u8;
                }
                out[o + 3] = (a.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area_of(poly: &[Vec2], tri: &[u32]) -> f32 {
        tri.chunks(3)
            .map(|t| {
                let (a, b, c) = (
                    poly[t[0] as usize],
                    poly[t[1] as usize],
                    poly[t[2] as usize],
                );
                0.5 * cross(b - a, c - a)
            })
            .sum()
    }

    #[test]
    fn un_polygone_concave_est_pave_sans_trou_ni_recouvrement() {
        // Un « L » : aire 3.
        let l = [
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 2.0),
            Vec2::new(0.0, 2.0),
        ];
        let t = triangulate(&l);
        assert_eq!(t.len(), 3 * (l.len() - 2));
        assert!((area_of(&l, &t) - 3.0).abs() < 1e-5);
        // Même résultat si le polygone est donné à l'envers.
        let mut r = l;
        r.reverse();
        let t = triangulate(&r);
        assert!((area_of(&r, &t) - 3.0).abs() < 1e-5);
    }

    #[test]
    fn le_contour_de_la_france_est_lu_et_pave_exactement() {
        let rings = parse_rings(CONTOUR);
        assert_eq!(rings.len(), 2);
        assert_eq!(rings[0].name, "METROPOLE");
        assert_eq!(rings[1].name, "CORSE");
        for r in &rings {
            let p: Vec<Vec2> = r.pts.iter().map(|&(lo, la)| project(lo, la)).collect();
            let t = triangulate(&p);
            // La somme des aires des triangles égale l'aire du polygone : pavage exact.
            let want = signed_area(&p).abs();
            let got = area_of(&p, &t).abs();
            assert!(
                (got - want).abs() / want < 1e-3,
                "{} : {got} contre {want}",
                r.name
            );
        }
        // L'hexagone fait environ 9° de large (est-ouest, corrigé de la latitude) et 9° de haut.
        let (lo, hi) = bounds(&rings[..1]);
        assert!((hi.x - lo.x - 9.0).abs() < 1.0, "{lo:?} {hi:?}");
        assert!((hi.y - lo.y - 9.0).abs() < 1.0, "{lo:?} {hi:?}");
    }

    #[test]
    fn les_aerodromes_sont_lus_et_jouables() {
        let sites = parse_sites(AERODROMES);
        assert!(sites.len() >= 15, "{}", sites.len());
        let corbas = sites.iter().find(|s| s.ident == "LFHJ").unwrap();
        assert_eq!(corbas.short_name(), "Lyon Corbas");
        assert!((corbas.lat - 45.65).abs() < 0.05 && (corbas.lon - 4.91).abs() < 0.05);
        assert!(sites.iter().all(|s| s.playable()));
        assert!(
            sites
                .iter()
                .all(|s| s.ident != "FR-1254" && s.ident != "LFYR")
        );
        // Tous les sites sont dans la boîte de la France métropolitaine.
        for s in &sites {
            assert!(
                (41.0..51.5).contains(&s.lat) && (-5.5..10.0).contains(&s.lon),
                "{s:?}"
            );
        }
        let nm = sites.iter().find(|s| s.ident == "LFMG").unwrap();
        assert_eq!(nm.short_name(), "Montagne Noire");
    }

    #[test]
    fn la_carte_rasterisee_place_les_villes_au_bon_endroit() {
        let rings = parse_rings(CONTOUR);
        let view = MapView::fit(&rings);
        let size = 400usize;
        let img = rasterize(&rings, &view, size);
        let alpha_at = |lon: f64, lat: f64| {
            let u = view.unit_of(lon, lat);
            let (x, y) = ((u.x * size as f32) as usize, (u.y * size as f32) as usize);
            img[(y * size + x) * 4 + 3]
        };
        // Terre : Paris, Lyon, Toulouse, Strasbourg (assez loin du contour).
        for (nom, lon, lat) in [
            ("Paris", 2.35, 48.85),
            ("Lyon", 4.85, 45.75),
            ("Toulouse", 1.44, 43.6),
            ("Bourges", 2.4, 47.08),
        ] {
            assert!(alpha_at(lon, lat) > 100, "{nom}");
        }
        // Mer : golfe de Gascogne, Manche, Méditerranée au large.
        for (nom, lon, lat) in [
            ("Gascogne", -4.0, 45.5),
            ("Mediterranee", 5.0, 42.0),
            ("Manche", -1.0, 50.3),
        ] {
            assert_eq!(alpha_at(lon, lat), 0, "{nom}");
        }
        // Les sites tiennent dans le carré.
        for s in parse_sites(AERODROMES) {
            let u = view.unit_of(s.lon, s.lat);
            assert!(
                (0.0..1.0).contains(&u.x) && (0.0..1.0).contains(&u.y),
                "{s:?}"
            );
        }
        // Part de pixels couverts : la France couvre ~ 25 à 45 % du carré cadré.
        let covered = img.chunks(4).filter(|p| p[3] > 100).count() as f32 / (size * size) as f32;
        assert!((0.2..0.5).contains(&covered), "{covered}");
    }
}
