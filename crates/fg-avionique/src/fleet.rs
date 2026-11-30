//! Configuration du variomètre sonore **par planeur** : un fichier texte que le club complète (`config/vario-par-planeur.txt`).
//!
//! Format : une ligne par planeur, `nom = profil [volume=0.8] [filtre=1.5] [bande-morte=0.3]`, `#` commence un commentaire.
//! Exemple : `ASH 31 Mi = lxnav volume=0.8 filtre=1.5`. Le profil est l'un de ceux de [`VarioProfile::parse`] ; `aucun`
//! (ou `pneumatique`) donne un planeur sans variomètre sonore. Le simulateur **n'invente aucune affectation** : un planeur
//! absent du fichier garde le profil par défaut.

use crate::audio::{VarioProfile, VarioSpec};

/// Une ligne du fichier : le planeur et son variomètre.
#[derive(Clone, Debug, PartialEq)]
pub struct VarioEntry {
    pub glider: String,
    pub spec: VarioSpec,
}

/// Lit le fichier de configuration. Les lignes vides et les commentaires sont ignorés ; une ligne illisible est une erreur
/// qui nomme sa ligne (rien n'est deviné).
pub fn parse_vario_config(text: &str) -> Result<Vec<VarioEntry>, String> {
    let mut out: Vec<VarioEntry> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let at = |m: &str| format!("ligne {} : {m} ({raw:?})", i + 1);
        let (name, rest) = line
            .split_once('=')
            .ok_or_else(|| at("attendu « nom = profil »"))?;
        let name = name.trim();
        if name.is_empty() {
            return Err(at("nom de planeur vide"));
        }
        let mut words = rest.split_whitespace();
        let profile_word = words.next().ok_or_else(|| at("profil manquant"))?;
        let profile = VarioProfile::parse(profile_word)
            .ok_or_else(|| at(&format!("profil inconnu « {profile_word} »")))?;
        let mut spec = VarioSpec::new(profile);
        for w in words {
            let (k, v) = w
                .split_once('=')
                .ok_or_else(|| at(&format!("option illisible « {w} »")))?;
            let v: f64 = v
                .replace(',', ".")
                .parse()
                .map_err(|_| at(&format!("valeur non numérique « {v} »")))?;
            if !v.is_finite() {
                return Err(at("valeur non finie"));
            }
            spec = match k {
                "volume" => spec.with_volume(v),
                "filtre" => spec.with_filter(Some(v)),
                // Bande morte symétrique autour de zéro : ± v m/s (le variomètre se tait dans cette plage).
                "bande-morte" => spec.with_deadband(Some((-v.abs(), v.abs()))),
                _ => return Err(at(&format!("option inconnue « {k} »"))),
            };
        }
        // Un planeur répété : la dernière ligne l'emporte.
        out.retain(|e| !e.glider.eq_ignore_ascii_case(name));
        out.push(VarioEntry {
            glider: name.to_string(),
            spec: spec.sanitized(),
        });
    }
    Ok(out)
}

/// Variomètre configuré pour `glider` (sans tenir compte de la casse), s'il y en a un.
pub fn spec_for<'a>(entries: &'a [VarioEntry], glider: &str) -> Option<&'a VarioSpec> {
    entries
        .iter()
        .find(|e| e.glider.eq_ignore_ascii_case(glider.trim()))
        .map(|e| &e.spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_profils_les_options_et_ignore_les_commentaires() {
        let t = "# flotte du club\n\nASH 31 Mi = lxnav volume=0.8 filtre=1,5  # électrique\nASK 13 = aucun\n";
        let v = parse_vario_config(t).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].glider, "ASH 31 Mi");
        assert_eq!(v[0].spec.profile, VarioProfile::Lxnav);
        assert!((v[0].spec.volume - 0.8).abs() < 1e-9);
        assert!((v[0].spec.filter_s.unwrap() - 1.5).abs() < 1e-9);
        assert_eq!(v[1].spec.profile, VarioProfile::None);
    }

    #[test]
    fn un_planeur_pneumatique_est_muet() {
        let v = parse_vario_config("ASK 13 = pneumatique").unwrap();
        assert_eq!(spec_for(&v, "ask 13").unwrap().profile, VarioProfile::None);
    }

    #[test]
    fn les_erreurs_nomment_la_ligne_et_rien_n_est_devine() {
        for (t, mot) in [
            ("ASH = ", "profil manquant"),
            ("ASH = inconnu", "profil inconnu"),
            ("pas de signe egal", "attendu"),
            (" = lxnav", "nom de planeur vide"),
            ("ASH = lxnav volume", "option illisible"),
            ("ASH = lxnav volume=beaucoup", "non numérique"),
            ("ASH = lxnav volume=NaN", "non finie"),
            ("ASH = lxnav couleur=1", "option inconnue"),
        ] {
            let e = parse_vario_config(t).unwrap_err();
            assert!(e.contains("ligne 1") && e.contains(mot), "{t:?} → {e}");
        }
    }

    #[test]
    fn la_derniere_ligne_d_un_planeur_repete_l_emporte_et_les_valeurs_sont_bornees() {
        let v = parse_vario_config("X = lxnav\nx = borgelt volume=9\n").unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].spec.profile, VarioProfile::Borgelt);
        assert!(v[0].spec.volume <= 1.0, "{}", v[0].spec.volume);
    }

    #[test]
    fn planeur_absent_pas_de_profil() {
        let v = parse_vario_config("A = lxnav").unwrap();
        assert!(spec_for(&v, "B").is_none());
        assert!(parse_vario_config("").unwrap().is_empty());
    }
}
