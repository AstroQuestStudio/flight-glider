//! La fiche d'un bâtiment (attributs de la BD TOPO® de l'IGN, Licence Ouverte Etalab 2.0) et le **style** qu'on en tire :
//! forme du toit, matière des murs, couverture. Les codes des matériaux sont ceux des fichiers fonciers (fiche 16
//! « DMATGM / DMATTO » du Cerema : murs 1 pierre, 2 meulière, 3 béton, 4 briques, 5 aggloméré, 6 bois, 9 autres ;
//! toiture 1 tuiles, 2 ardoises, 3 zinc ou aluminium, 4 béton, 9 autres). Ce que la fiche ne dit pas est choisi au hasard
//! (hachage de la position) dans des proportions **NON VÉRIFIÉES**.

use serde_json::Value;

/// Montée de toit (m) en dessous de laquelle on tient le toit pour plat.
pub const TOIT_PLAT: f32 = 0.5;

/// Usage principal déclaré.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Usage {
    #[default]
    Inconnu,
    Residentiel,
    Annexe,
    Agricole,
    Commercial,
    Industriel,
    Religieux,
    Sportif,
}

/// Nature du bâti, quand elle change son allure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Nature {
    #[default]
    Ordinaire,
    Eglise,
    Chateau,
    /// « Industriel, agricole ou commercial », silo : de grandes boîtes.
    Hangar,
}

/// Ce que la BD TOPO dit d'un bâtiment, en plus de son emprise et de sa hauteur.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fiche {
    /// Montée du toit mesurée (m) : `altitude_maximale_toit − altitude_minimale_toit`, `None` si l'une manque.
    pub toit: Option<f32>,
    /// Code du matériau principal des murs (0 inconnu).
    pub murs: u8,
    /// Code du matériau principal de la toiture (0 inconnu).
    pub couverture: u8,
    pub usage: Usage,
    pub nature: Nature,
    /// Année de `date_d_apparition` (0 inconnue).
    pub annee: u16,
    /// `construction_legere`.
    pub leger: bool,
}

/// Premier chiffre non nul d'un code de matériaux à deux chiffres (« 05 » et « 50 » désignent le même).
fn code(v: Option<&Value>) -> u8 {
    v.and_then(Value::as_str)
        .and_then(|s| s.chars().filter_map(|c| c.to_digit(10)).find(|&d| d != 0))
        .unwrap_or(0) as u8
}

impl Fiche {
    /// Lit la fiche dans les propriétés GeoJSON d'un bâtiment.
    pub fn lire(props: Option<&Value>) -> Self {
        let get = |k: &str| props.and_then(|p| p.get(k));
        let nombre = |k: &str| get(k).and_then(Value::as_f64);
        let texte = |k: &str| get(k).and_then(Value::as_str).unwrap_or("");
        let toit = nombre("altitude_maximale_toit")
            .zip(nombre("altitude_minimale_toit"))
            .map(|(haut, bas)| (haut - bas).clamp(0.0, 10.0) as f32);
        let usage = match texte("usage_1") {
            "Résidentiel" => Usage::Residentiel,
            "Annexe" => Usage::Annexe,
            "Agricole" => Usage::Agricole,
            "Commercial et services" => Usage::Commercial,
            "Industriel" => Usage::Industriel,
            "Religieux" => Usage::Religieux,
            "Sportif" => Usage::Sportif,
            _ => Usage::Inconnu,
        };
        let nature = match texte("nature") {
            "Eglise" | "Chapelle" => Nature::Eglise,
            "Château" | "Tour, donjon" | "Fort, blockhaus, casemate" => Nature::Chateau,
            "Industriel, agricole ou commercial" | "Silo" => Nature::Hangar,
            _ => Nature::Ordinaire,
        };
        let annee = texte("date_d_apparition")
            .get(..4)
            .and_then(|a| a.parse().ok())
            .unwrap_or(0);
        Fiche {
            toit,
            murs: code(get("materiaux_des_murs")),
            couverture: code(get("materiaux_de_la_toiture")),
            usage,
            nature,
            annee,
            leger: get("construction_legere").and_then(Value::as_bool) == Some(true),
        }
    }
}

/// Allure d'ensemble d'un bâtiment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Avant 1945 : pierre, fenêtres hautes à petits carreaux, volets de bois.
    Ancien = 0,
    /// 1945-1965 : la reconstruction, pierre ou enduit clair, encadrements de pierre.
    Reconstruction = 1,
    /// Depuis 1966 : enduit, baies larges, volets roulants, portail de garage.
    Pavillon = 2,
    /// Exploitation ou entrepôt : bardage, grand portail, pas de fenêtres.
    Hangar = 3,
    /// Commerce : vitrine au rez-de-chaussée.
    Commerce = 4,
    /// Église, château : pierre et hautes baies étroites.
    Monument = 5,
    /// Garage, abri : une porte, pas de fenêtres.
    Annexe = 6,
}

/// Matière des murs (le numéro est la couche du shader des façades).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paroi {
    Enduit = 0,
    Brique = 1,
    Pierre = 2,
    Beton = 3,
    Bois = 4,
    Metal = 5,
}

/// Couverture d'un toit en pente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Couverture {
    Tuile = 0,
    Ardoise = 1,
    /// Bac acier, fibrociment, zinc.
    Metal = 2,
    /// Béton, membrane.
    Plate = 3,
}

/// Style d'un bâtiment d'après sa fiche et son emprise (m²) ; `h` : hachage de sa position, pour ce que la fiche tait.
pub fn style(f: &Fiche, aire: f64, h: u64) -> Style {
    if matches!(f.nature, Nature::Eglise | Nature::Chateau) || f.usage == Usage::Religieux {
        return Style::Monument;
    }
    if f.usage == Usage::Annexe || aire < 30.0 || (f.leger && aire < 90.0) {
        return Style::Annexe;
    }
    if f.usage == Usage::Commercial {
        return Style::Commerce;
    }
    if matches!(
        f.usage,
        Usage::Agricole | Usage::Industriel | Usage::Sportif
    ) || f.nature == Nature::Hangar
        || f.leger
    {
        return Style::Hangar;
    }
    match f.annee {
        1..=1944 => Style::Ancien,
        1945..=1965 => Style::Reconstruction,
        0 if matches!(f.murs, 1 | 2) => Style::Ancien,
        0 if aire > 700.0 && f.usage == Usage::Inconnu => Style::Hangar,
        0 => match h % 100 {
            0..40 => Style::Ancien,
            40..62 => Style::Reconstruction,
            _ => Style::Pavillon,
        },
        _ => Style::Pavillon,
    }
}

/// Matière des murs : celle de la fiche, sinon celle qui va avec le style.
pub fn paroi(f: &Fiche, style: Style, h: u64) -> Paroi {
    let t = (h >> 16) % 100;
    match f.murs {
        1 | 2 => return Paroi::Pierre,
        3 => {
            return if style == Style::Hangar {
                Paroi::Beton
            } else {
                Paroi::Enduit
            };
        }
        4 => return Paroi::Brique,
        5 => return Paroi::Enduit,
        6 => return Paroi::Bois,
        _ => {}
    }
    match style {
        Style::Ancien if t < 72 => Paroi::Pierre,
        Style::Reconstruction if t < 45 => Paroi::Pierre,
        Style::Pavillon if t < 10 => Paroi::Brique,
        Style::Monument => Paroi::Pierre,
        Style::Hangar if t < 60 => Paroi::Metal,
        Style::Hangar if t < 85 => Paroi::Beton,
        Style::Hangar => Paroi::Bois,
        Style::Annexe if t < 30 => Paroi::Metal,
        Style::Annexe if t < 55 => Paroi::Bois,
        Style::Annexe if t < 75 => Paroi::Pierre,
        Style::Commerce if t < 25 => Paroi::Metal,
        _ => Paroi::Enduit,
    }
}

/// Couverture : celle de la fiche, sinon celle que montre la photo aérienne (sRGB), sinon celle du style.
pub fn couverture(f: &Fiche, style: Style, photo: Option<[u8; 3]>, h: u64) -> Couverture {
    match f.couverture {
        1 => return Couverture::Tuile,
        2 => return Couverture::Ardoise,
        3 => return Couverture::Metal,
        4 => return Couverture::Plate,
        _ => {}
    }
    // Un château sans toit mesuré est découvert : terrasses et chemin de ronde.
    if f.nature == Nature::Chateau && f.toit.is_none_or(|m| m < TOIT_PLAT) {
        return Couverture::Plate;
    }
    if let Some([r, v, b]) = photo {
        let (r, v, b) = (i32::from(r), i32::from(v), i32::from(b));
        let clarte = (r + v + b) / 3;
        return if r - b > 28 {
            Couverture::Tuile
        } else if clarte > 150 {
            Couverture::Metal
        } else if b + 8 >= r {
            Couverture::Ardoise
        } else {
            Couverture::Tuile
        };
    }
    let t = (h >> 32) % 100;
    match style {
        Style::Hangar | Style::Annexe => Couverture::Metal,
        Style::Monument => Couverture::Ardoise,
        Style::Reconstruction if t < 50 => Couverture::Ardoise,
        _ if t < 25 => Couverture::Ardoise,
        _ => Couverture::Tuile,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn la_fiche_lit_les_codes_et_le_faitage() {
        let p = json!({
            "altitude_minimale_toit": 52.0, "altitude_maximale_toit": 54.5,
            "materiaux_des_murs": "01", "materiaux_de_la_toiture": "20",
            "usage_1": "Résidentiel", "nature": "Indifférenciée",
            "date_d_apparition": "1912-01-01", "construction_legere": false,
        });
        let f = Fiche::lire(Some(&p));
        assert_eq!(f.toit, Some(2.5));
        assert_eq!((f.murs, f.couverture, f.annee), (1, 2, 1912));
        assert_eq!(f.usage, Usage::Residentiel);
        assert_eq!(style(&f, 90.0, 7), Style::Ancien);
        assert_eq!(paroi(&f, Style::Ancien, 7), Paroi::Pierre);
        assert_eq!(couverture(&f, Style::Ancien, None, 7), Couverture::Ardoise);
        // Sans propriétés, tout est inconnu.
        assert_eq!(Fiche::lire(None), Fiche::default());
    }

    #[test]
    fn le_style_suit_l_usage_puis_l_annee() {
        let mut f = Fiche {
            annee: 1998,
            ..Fiche::default()
        };
        assert_eq!(style(&f, 120.0, 0), Style::Pavillon);
        f.annee = 1952;
        assert_eq!(style(&f, 120.0, 0), Style::Reconstruction);
        f.usage = Usage::Agricole;
        assert_eq!(style(&f, 500.0, 0), Style::Hangar);
        f.usage = Usage::Annexe;
        assert_eq!(style(&f, 40.0, 0), Style::Annexe);
        f.nature = Nature::Eglise;
        assert_eq!(style(&f, 400.0, 0), Style::Monument);
    }

    #[test]
    fn un_chateau_sans_toit_est_decouvert() {
        let f = Fiche {
            nature: Nature::Chateau,
            ..Fiche::default()
        };
        assert_eq!(style(&f, 900.0, 0), Style::Monument);
        assert_eq!(couverture(&f, Style::Monument, None, 0), Couverture::Plate);
    }

    #[test]
    fn la_photo_departage_les_couvertures_inconnues() {
        let f = Fiche::default();
        let c = |p| couverture(&f, Style::Pavillon, Some(p), 0);
        assert_eq!(c([170, 110, 90]), Couverture::Tuile);
        assert_eq!(c([90, 95, 105]), Couverture::Ardoise);
        assert_eq!(c([190, 192, 195]), Couverture::Metal);
    }
}
