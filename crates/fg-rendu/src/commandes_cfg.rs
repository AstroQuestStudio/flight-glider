//! Affectation des axes d'un joystick, d'un palonnier ou d'une manette des gaz : `config/commandes.txt`.
//!
//! Une ligne par fonction : `fonction=axe[,inverse][,zone-morte=0,05][,courbe=1,0][,min=-1][,max=1]` (`#` commentaire). Sans
//! fichier ou sans ligne, le comportement d'avant est conservé (manette de console : stick gauche, gâchette droite).
//!
//! Chaîne de traitement d'une valeur brute (voir `docs/recherche/25`) : étalonnage `min..max` vers −1..1, zone morte, courbe
//! (exposant), inversion, puis mise à l'échelle de la fonction (−1..1 ou 0..1). Bevy ne fournit rien de cela : tout est ici.
//! **Non essayé avec un vrai joystick** (aucun matériel sur la machine de développement) : seuls le calcul et la lecture du
//! fichier sont testés.

use bevy::prelude::*;

pub const CONFIG_FILE: &str = "config/commandes.txt";

/// Fonctions pilotables par un axe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Function {
    Roll,
    Pitch,
    Rudder,
    Airbrake,
    Throttle,
    Flap,
}

impl Function {
    pub const ALL: [Function; 6] = [
        Function::Roll,
        Function::Pitch,
        Function::Rudder,
        Function::Airbrake,
        Function::Throttle,
        Function::Flap,
    ];

    /// Nom dans le fichier (sans accent).
    pub fn key(self) -> &'static str {
        match self {
            Function::Roll => "roulis",
            Function::Pitch => "tangage",
            Function::Rudder => "palonnier",
            Function::Airbrake => "aerofreins",
            Function::Throttle => "gaz",
            Function::Flap => "volets",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.key() == s.trim())
    }

    /// Les aérofreins et les gaz vont de 0 à 1 ; le reste de −1 à 1.
    pub fn unit_range(self) -> bool {
        matches!(self, Function::Airbrake | Function::Throttle)
    }
}

/// Ce qu'on lit sur la manette : un axe ou la valeur analogique d'un bouton (gâchette).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Axis(GamepadAxis),
    Button(GamepadButton),
}

const AXES: [(&str, GamepadAxis); 6] = [
    ("LeftStickX", GamepadAxis::LeftStickX),
    ("LeftStickY", GamepadAxis::LeftStickY),
    ("LeftZ", GamepadAxis::LeftZ),
    ("RightStickX", GamepadAxis::RightStickX),
    ("RightStickY", GamepadAxis::RightStickY),
    ("RightZ", GamepadAxis::RightZ),
];

const BUTTONS: [(&str, GamepadButton); 4] = [
    ("LeftTrigger", GamepadButton::LeftTrigger),
    ("LeftTrigger2", GamepadButton::LeftTrigger2),
    ("RightTrigger", GamepadButton::RightTrigger),
    ("RightTrigger2", GamepadButton::RightTrigger2),
];

impl Source {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if let Some((_, a)) = AXES.iter().find(|(n, _)| *n == s) {
            return Some(Source::Axis(*a));
        }
        if let Some((_, b)) = BUTTONS.iter().find(|(n, _)| *n == s) {
            return Some(Source::Button(*b));
        }
        // `Other(n)` : axe non standard, numéro tel que l'affiche `--axes`.
        if let Some(n) = s.strip_prefix("Other(").and_then(|r| r.strip_suffix(')')) {
            return n.trim().parse().ok().map(|n| Source::Axis(GamepadAxis::Other(n)));
        }
        None
    }

    pub fn name(self) -> String {
        match self {
            Source::Axis(GamepadAxis::Other(n)) => format!("Other({n})"),
            Source::Axis(a) => AXES
                .iter()
                .find(|(_, x)| *x == a)
                .map_or_else(|| format!("{a:?}"), |(n, _)| (*n).to_string()),
            Source::Button(b) => BUTTONS
                .iter()
                .find(|(_, x)| *x == b)
                .map_or_else(|| format!("{b:?}"), |(n, _)| (*n).to_string()),
        }
    }

    /// Valeur brute lue sur la manette, `None` tant que l'axe n'a jamais bougé.
    pub fn read(self, pad: &Gamepad) -> Option<f32> {
        match self {
            Source::Axis(a) => pad.get(a),
            Source::Button(b) => pad.get(b),
        }
    }
}

/// Affectation d'une fonction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Binding {
    pub source: Source,
    pub invert: bool,
    /// Zone morte autour du centre, de 0 à 0,5 (après étalonnage, sur −1..1).
    pub deadzone: f32,
    /// Exposant de la courbe : 1 = linéaire, > 1 = plus doux au centre.
    pub curve: f32,
    /// Valeurs brutes du bas et du haut de la course (étalonnage).
    pub min: f32,
    pub max: f32,
}

impl Binding {
    pub fn new(source: Source) -> Self {
        Self {
            source,
            invert: false,
            deadzone: 0.0,
            curve: 1.0,
            min: -1.0,
            max: 1.0,
        }
    }

    /// Valeur de la fonction pour une valeur brute : −1..1, ou 0..1 si `unit`.
    pub fn shape(&self, raw: f32, unit: bool) -> f32 {
        let span = (self.max - self.min).abs().max(1e-3);
        let mut v = ((raw - self.min.min(self.max)) / span * 2.0 - 1.0).clamp(-1.0, 1.0);
        let dz = self.deadzone.clamp(0.0, 0.5);
        if v.abs() <= dz {
            v = 0.0;
        } else {
            // Réétalonne la course restante pour qu'elle reste pleine (−1..1) après la zone morte.
            v = v.signum() * (v.abs() - dz) / (1.0 - dz);
        }
        v = v.signum() * v.abs().powf(self.curve.clamp(0.2, 4.0));
        if self.invert {
            v = -v;
        }
        if unit { (v + 1.0) * 0.5 } else { v }
    }
}

/// Affectations lues dans `config/commandes.txt`.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Bindings(pub Vec<(Function, Binding)>);

impl Bindings {
    pub fn get(&self, f: Function) -> Option<&Binding> {
        self.0.iter().find(|(g, _)| *g == f).map(|(_, b)| b)
    }

    /// Lit le texte du fichier ; renvoie aussi les lignes ignorées (avec la raison) pour les signaler.
    pub fn parse(text: &str) -> (Self, Vec<String>) {
        let mut out: Vec<(Function, Binding)> = Vec::new();
        let mut ignored = Vec::new();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, rest)) = line.split_once('=') else {
                ignored.push(format!("« {line} » : pas de signe égal"));
                continue;
            };
            let Some(f) = Function::parse(key) else {
                ignored.push(format!("« {key} » : fonction inconnue"));
                continue;
            };
            let mut parts = rest.split(',').map(str::trim);
            let Some(src) = parts.next().and_then(Source::parse) else {
                ignored.push(format!("« {line} » : axe inconnu"));
                continue;
            };
            let mut b = Binding::new(src);
            // Valeurs décimales avec virgule ou point : la virgule sépare déjà les options, on accepte donc le point seul.
            for opt in parts {
                match opt.split_once('=') {
                    None if opt == "inverse" => b.invert = true,
                    Some(("zone-morte", v)) => b.deadzone = v.trim().parse().unwrap_or(b.deadzone),
                    Some(("courbe", v)) => b.curve = v.trim().parse().unwrap_or(b.curve),
                    Some(("min", v)) => b.min = v.trim().parse().unwrap_or(b.min),
                    Some(("max", v)) => b.max = v.trim().parse().unwrap_or(b.max),
                    _ => ignored.push(format!("« {opt} » : option inconnue pour {}", f.key())),
                }
            }
            if !(b.deadzone.is_finite() && b.curve.is_finite() && b.min.is_finite() && b.max.is_finite()) {
                ignored.push(format!("« {line} » : valeur non finie"));
                continue;
            }
            // Une fonction par axe : deux lignes pour la même fonction, la dernière gagne.
            out.retain(|(g, _)| *g != f);
            out.push((f, b));
        }
        (Self(out), ignored)
    }

    pub fn to_text(&self) -> String {
        let mut s = String::from(
            "# Axes (écrit par le simulateur ; modifiable à la main). fonction=axe[,inverse][,zone-morte=0.05][,courbe=1.0][,min=-1][,max=1]\n# Fonctions : roulis, tangage, palonnier, aerofreins, gaz, volets. Axes : LeftStickX, LeftStickY, LeftZ, RightStickX, RightStickY, RightZ, LeftTrigger, LeftTrigger2, RightTrigger, RightTrigger2, Other(n).\n",
        );
        for (f, b) in &self.0 {
            s.push_str(&format!("{}={}", f.key(), b.source.name()));
            if b.invert {
                s.push_str(",inverse");
            }
            s.push_str(&format!(
                ",zone-morte={},courbe={},min={},max={}\n",
                b.deadzone, b.curve, b.min, b.max
            ));
        }
        s
    }

    pub fn load() -> Self {
        match std::fs::read_to_string(CONFIG_FILE) {
            Ok(t) => {
                let (b, ignored) = Self::parse(&t);
                for i in ignored {
                    eprintln!("commandes : ligne ignorée, {i}");
                }
                b
            }
            Err(_) => Self::default(),
        }
    }
}

/// `--axes` : affiche en continu, dans la console, la valeur de chaque axe et bouton analogique des manettes branchées, pour
/// savoir quel numéro écrire dans `config/commandes.txt`.
pub fn print_axes(pads: Query<(&Name, &Gamepad)>, time: Res<Time>, mut last: Local<f32>) {
    if !std::env::args().any(|a| a == "--axes") {
        return;
    }
    *last += time.delta_secs();
    if *last < 0.5 {
        return;
    }
    *last = 0.0;
    for (name, pad) in &pads {
        let mut line = format!("manette « {name} » :");
        for (n, a) in AXES {
            if let Some(v) = pad.get(a) {
                line.push_str(&format!("  {n}={v:+.2}"));
            }
        }
        for (n, b) in BUTTONS {
            if let Some(v) = pad.get(b) {
                line.push_str(&format!("  {n}={v:+.2}"));
            }
        }
        for code in 0x10000u32..0x1000Au32 {
            if let Some(v) = pad.get(GamepadAxis::Other(code)) {
                line.push_str(&format!("  Other({code})={v:+.2}"));
            }
        }
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(src: Source) -> Binding {
        Binding::new(src)
    }

    #[test]
    fn le_traitement_est_neutre_par_defaut_et_borne() {
        let x = b(Source::Axis(GamepadAxis::LeftStickX));
        for v in [-1.0, -0.4, 0.0, 0.7, 1.0] {
            assert!((x.shape(v, false) - v).abs() < 1e-6, "{v}");
        }
        // Hors course : borné.
        assert_eq!(x.shape(3.0, false), 1.0);
        assert_eq!(x.shape(-3.0, false), -1.0);
        // Mise à l'échelle 0..1.
        assert!((x.shape(-1.0, true)).abs() < 1e-6 && (x.shape(1.0, true) - 1.0).abs() < 1e-6);
        assert!((x.shape(0.0, true) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn inversion_zone_morte_et_courbe() {
        let mut x = b(Source::Axis(GamepadAxis::LeftStickY));
        x.invert = true;
        assert!((x.shape(0.5, false) + 0.5).abs() < 1e-6);
        x.invert = false;
        x.deadzone = 0.1;
        assert_eq!(x.shape(0.05, false), 0.0);
        // La course restante reste pleine : 1,0 donne toujours 1,0, et 0,55 donne 0,5.
        assert!((x.shape(1.0, false) - 1.0).abs() < 1e-6);
        assert!((x.shape(0.55, false) - 0.5).abs() < 1e-6);
        x.deadzone = 0.0;
        x.curve = 2.0;
        assert!((x.shape(0.5, false) - 0.25).abs() < 1e-6);
        assert!((x.shape(-0.5, false) + 0.25).abs() < 1e-6, "la courbe garde le signe");
        // Exposant fou : borné, jamais de NaN.
        x.curve = 99.0;
        assert!(x.shape(0.3, false).is_finite());
    }

    #[test]
    fn l_etalonnage_ramene_la_course_reelle_sur_moins_un_a_un() {
        // Un manche dont la course brute va de −0,6 à 0,8.
        let mut x = b(Source::Axis(GamepadAxis::Other(65538)));
        x.min = -0.6;
        x.max = 0.8;
        assert!((x.shape(-0.6, false) + 1.0).abs() < 1e-5);
        assert!((x.shape(0.8, false) - 1.0).abs() < 1e-5);
        assert!((x.shape(0.1, false)).abs() < 1e-5, "le centre réel est à 0,1");
        // Une manette des gaz de 0 à 1 (min=0, max=1) lue en 0..1.
        let mut g = b(Source::Axis(GamepadAxis::LeftZ));
        g.min = 0.0;
        g.max = 1.0;
        assert!(g.shape(0.0, true).abs() < 1e-6);
        assert!((g.shape(1.0, true) - 1.0).abs() < 1e-6);
        assert!((g.shape(0.5, true) - 0.5).abs() < 1e-6);
        // Min et max inversés dans le fichier : même résultat.
        let mut r = g;
        r.min = 1.0;
        r.max = 0.0;
        assert!((r.shape(0.25, true) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn lecture_et_ecriture_du_fichier() {
        let text = "# essai\nroulis=LeftStickX\ntangage=LeftStickY,inverse\npalonnier=Other(65546),zone-morte=0.05,courbe=1.5\naerofreins=RightTrigger2,min=0,max=1\ngaz=LeftZ,min=0,max=1\nvolets=RightZ\nn'importe=quoi\nroulis=LeftStickX,inverse\nfonction=\n";
        let (c, ignored) = Bindings::parse(text);
        assert_eq!(c.0.len(), 6, "{:?}", c.0);
        assert!(ignored.len() >= 2, "{ignored:?}");
        // La dernière ligne d'une même fonction gagne.
        assert!(c.get(Function::Roll).unwrap().invert);
        assert!(c.get(Function::Pitch).unwrap().invert);
        let p = c.get(Function::Rudder).unwrap();
        assert_eq!(p.source, Source::Axis(GamepadAxis::Other(65546)));
        assert!((p.deadzone - 0.05).abs() < 1e-6 && (p.curve - 1.5).abs() < 1e-6);
        assert_eq!(
            c.get(Function::Airbrake).unwrap().source,
            Source::Button(GamepadButton::RightTrigger2)
        );
        // Aller-retour.
        let (again, ign2) = Bindings::parse(&c.to_text());
        assert!(ign2.is_empty(), "{ign2:?}");
        assert_eq!(again, c);
    }

    #[test]
    fn les_lignes_invalides_sont_ignorees_sans_panique() {
        for bad in [
            "roulis",
            "roulis=",
            "roulis=AxeInexistant",
            "roulis=Other(abc)",
            "roulis=LeftStickX,courbe=NaN",
            "=LeftStickX",
            "gaz=LeftZ,inconnu=3",
        ] {
            let (c, ign) = Bindings::parse(bad);
            assert!(
                c.0.is_empty() || !ign.is_empty(),
                "{bad} : ni affectation ignorée ni signalée"
            );
        }
        let (c, _) = Bindings::parse("roulis=LeftStickX,courbe=NaN");
        assert!(c.0.is_empty(), "valeur non finie refusée");
    }

    #[test]
    fn les_noms_de_sources_font_l_aller_retour() {
        for n in ["LeftStickX", "RightZ", "LeftTrigger2", "RightTrigger", "Other(65540)"] {
            assert_eq!(Source::parse(n).unwrap().name(), n);
        }
        assert!(Source::parse("Autre").is_none());
        assert_eq!(Function::ALL.len(), 6);
        assert!(Function::Throttle.unit_range() && !Function::Roll.unit_range());
        for f in Function::ALL {
            assert_eq!(Function::parse(f.key()), Some(f));
        }
    }
}
