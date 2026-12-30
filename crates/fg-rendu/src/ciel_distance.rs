//! Référence du codec des distances de nuages : 16 bits en cinq segments au pas croissant (`docs/recherche/VOL-GPU-2.md`,
//! étude F ; `tools/labo_vol.py`). La carte graphique encode (`ciel_nuages.wesl`) et décode (`ciel_compose.wesl`) : ces
//! tests exécutent les lignes mêmes des deux shaders et les comparent à cette référence, sur tous les codes.

use std::collections::HashMap;

use naga::{
    BinaryOperator, Block, Expression, Function, Handle, Literal, LocalVariable, MathFunction,
    Module, ScalarKind, Statement,
};

/// Portée des rayons (m).
const PORTEE: f32 = 80_000.0;
/// Dernier code utilisé ; les 31 suivants sont réservés.
const DERNIER: u16 = 65_504;
/// Premier code, première distance (m) et pas (m) de chaque segment.
const SEGMENTS: [(u16, f32, f32); 5] = [
    (0, 0.0, 1.0 / 64.0),
    (19_200, 300.0, 1.0 / 16.0),
    (23_360, 560.0, 0.25),
    (25_600, 1_120.0, 1.0),
    (26_528, 2_048.0, 2.0),
];

/// Code le plus proche de `m`. Une distance qui n'est pas un nombre part au plus loin.
fn encoder(m: f32) -> u16 {
    if m.is_nan() {
        return DERNIER;
    }
    let d = m.clamp(0.0, PORTEE);
    let (premier, base, pas) = SEGMENTS
        .into_iter()
        .rev()
        .find(|&(_, base, _)| d > base)
        .unwrap_or(SEGMENTS[0]);
    let x = (d - base) / pas;
    let entier = x.floor();
    premier + entier as u16 + u16::from(x - entier >= 0.5)
}

fn decoder(q: u16) -> f32 {
    if q > DERNIER {
        return PORTEE;
    }
    let (premier, base, pas) = SEGMENTS
        .into_iter()
        .rev()
        .find(|&(premier, ..)| q >= premier)
        .unwrap_or(SEGMENTS[0]);
    base + f32::from(q - premier) * pas
}

/// Une valeur d'un shader.
#[derive(Clone, Copy, Debug)]
enum V {
    F(f32),
    U(u32),
    B(bool),
}

/// Les fonctions placées entre les balises `<codec>` d'un shader, analysées comme au lancement du jeu (`naga`).
fn extrait(source: &str) -> Module {
    let debut = source.find("// <codec>").expect("balise de début");
    let fin = source.find("// </codec>").expect("balise de fin");
    naga::front::wgsl::parse_str(&source[debut..fin]).expect("codec analysable")
}

/// Exécute sur le processeur une fonction d'un shader, instruction par instruction. Seul le nécessaire au codec est
/// connu : toute autre construction arrête le test, à compléter alors ici.
fn executer(module: &Module, nom: &str, args: &[V]) -> V {
    let (_, f) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some(nom))
        .unwrap_or_else(|| panic!("fonction {nom} absente"));
    let mut etat = Etat {
        f,
        args,
        calcule: HashMap::new(),
        locales: HashMap::new(),
    };
    for (h, locale) in f.local_variables.iter() {
        if let Some(init) = locale.init {
            let v = etat.valeur(init);
            etat.locales.insert(h, v);
        }
    }
    etat.bloc(&f.body).expect("la fonction rend une valeur")
}

struct Etat<'a> {
    f: &'a Function,
    args: &'a [V],
    calcule: HashMap<Handle<Expression>, V>,
    locales: HashMap<Handle<LocalVariable>, V>,
}

impl Etat<'_> {
    fn locale(&self, pointeur: Handle<Expression>) -> Handle<LocalVariable> {
        match self.f.expressions[pointeur] {
            Expression::LocalVariable(l) => l,
            ref autre => panic!("pointeur non géré : {autre:?}"),
        }
    }

    fn valeur(&mut self, h: Handle<Expression>) -> V {
        if let Some(&v) = self.calcule.get(&h) {
            return v;
        }
        match self.f.expressions[h] {
            Expression::Literal(Literal::F32(x)) => V::F(x),
            Expression::Literal(Literal::U32(x)) => V::U(x),
            Expression::FunctionArgument(i) => self.args[i as usize],
            Expression::Load { pointer } => self.locales[&self.locale(pointer)],
            Expression::Binary { op, left, right } => {
                use BinaryOperator as O;
                match (op, self.valeur(left), self.valeur(right)) {
                    (O::Add, V::F(a), V::F(b)) => V::F(a + b),
                    (O::Subtract, V::F(a), V::F(b)) => V::F(a - b),
                    (O::Multiply, V::F(a), V::F(b)) => V::F(a * b),
                    (O::Greater, V::F(a), V::F(b)) => V::B(a > b),
                    (O::GreaterEqual, V::F(a), V::F(b)) => V::B(a >= b),
                    (O::Add, V::U(a), V::U(b)) => V::U(a.wrapping_add(b)),
                    (O::Subtract, V::U(a), V::U(b)) => V::U(a.wrapping_sub(b)),
                    (O::Multiply, V::U(a), V::U(b)) => V::U(a.wrapping_mul(b)),
                    (O::Greater, V::U(a), V::U(b)) => V::B(a > b),
                    (O::GreaterEqual, V::U(a), V::U(b)) => V::B(a >= b),
                    (O::And, V::U(a), V::U(b)) => V::U(a & b),
                    (O::InclusiveOr, V::U(a), V::U(b)) => V::U(a | b),
                    (O::ShiftLeft, V::U(a), V::U(b)) => V::U(a << (b & 31)),
                    (O::ShiftRight, V::U(a), V::U(b)) => V::U(a >> (b & 31)),
                    autre => panic!("opération non gérée : {autre:?}"),
                }
            }
            Expression::Math {
                fun,
                arg,
                arg1,
                arg2,
                ..
            } => match (
                fun,
                self.valeur(arg),
                arg1.map(|h| self.valeur(h)),
                arg2.map(|h| self.valeur(h)),
            ) {
                (MathFunction::Floor, V::F(x), ..) => V::F(x.floor()),
                (MathFunction::Clamp, V::F(x), Some(V::F(bas)), Some(V::F(haut))) => {
                    V::F(x.clamp(bas, haut))
                }
                autre => panic!("fonction non gérée : {autre:?}"),
            },
            Expression::Select {
                condition,
                accept,
                reject,
            } => match self.valeur(condition) {
                V::B(true) => self.valeur(accept),
                _ => self.valeur(reject),
            },
            Expression::As {
                expr,
                kind,
                convert,
            } => match (self.valeur(expr), kind, convert) {
                // Sans conversion : les mêmes bits lus autrement (`bitcast`).
                (V::F(x), ScalarKind::Uint, None) => V::U(x.to_bits()),
                (V::F(x), ScalarKind::Uint, Some(4)) => V::U(x as u32),
                (V::U(x), ScalarKind::Float, Some(4)) => V::F(x as f32),
                autre => panic!("conversion non gérée : {autre:?}"),
            },
            ref autre => panic!("expression non gérée : {autre:?}"),
        }
    }

    fn bloc(&mut self, bloc: &Block) -> Option<V> {
        for instruction in bloc.iter() {
            match *instruction {
                Statement::Emit(ref plage) => {
                    for h in plage.clone() {
                        let v = self.valeur(h);
                        self.calcule.insert(h, v);
                    }
                }
                Statement::Store { pointer, value } => {
                    let v = self.valeur(value);
                    self.locales.insert(self.locale(pointer), v);
                }
                Statement::If {
                    condition,
                    ref accept,
                    ref reject,
                } => {
                    let branche = match self.valeur(condition) {
                        V::B(true) => accept,
                        _ => reject,
                    };
                    if let Some(v) = self.bloc(branche) {
                        return Some(v);
                    }
                }
                Statement::Block(ref interieur) => {
                    if let Some(v) = self.bloc(interieur) {
                        return Some(v);
                    }
                }
                Statement::Return { value } => return value.map(|h| self.valeur(h)),
                ref autre => panic!("instruction non gérée : {autre:?}"),
            }
        }
        None
    }
}

#[test]
fn tous_les_codes_font_l_aller_retour() {
    let mut avant = -1.0;
    for q in 0..=DERNIER {
        let z = decoder(q);
        assert!(z > avant, "échelle non monotone au code {q}");
        assert_eq!(encoder(z), q, "distance {z}");
        avant = z;
    }
    assert_eq!(avant, PORTEE);
    for q in DERNIER + 1..=u16::MAX {
        assert_eq!(decoder(q), PORTEE);
    }
}

#[test]
fn chaque_milieu_de_pas_et_chaque_valeur_invalide() {
    let mut pire = 0.0f32;
    for q in 0..DERNIER {
        let (a, b) = (decoder(q), decoder(q + 1));
        let milieu = a + (b - a) / 2.0;
        // Le milieu est exact en f32 : un cran en dessous reste sur le code bas, le milieu monte.
        assert_eq!((encoder(milieu.next_down()), encoder(milieu)), (q, q + 1));
        pire = pire.max(milieu - a);
    }
    assert_eq!(pire, 1.0);
    for (m, q) in [
        (f32::NAN, DERNIER),
        (f32::INFINITY, DERNIER),
        (1.0e30, DERNIER),
        (PORTEE.next_up(), DERNIER),
        (f32::NEG_INFINITY, 0),
        (-1.0, 0),
        (-0.0, 0),
    ] {
        assert_eq!(encoder(m), q, "{m}");
    }
}

fn entier(v: V) -> u32 {
    match v {
        V::U(x) => x,
        autre => panic!("entier attendu : {autre:?}"),
    }
}

#[test]
fn le_shader_encode_comme_la_reference_sur_tous_les_codes() {
    let module = extrait(include_str!("ciel_nuages.wesl"));
    let code = |m: f32| entier(executer(&module, "code_distance", &[V::F(m)]));
    for q in 0..=DERNIER {
        let z = decoder(q);
        assert_eq!(code(z), u32::from(q), "distance {z}");
        if q < DERNIER {
            let milieu = z + (decoder(q + 1) - z) / 2.0;
            assert_eq!(code(milieu.next_down()), u32::from(q), "sous {milieu}");
            assert_eq!(code(milieu), u32::from(q + 1), "milieu {milieu}");
        }
    }
    for m in [
        f32::NAN,
        -f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e30,
        -1.0,
        -0.0,
    ] {
        assert_eq!(code(m), u32::from(encoder(m)), "{m}");
    }
}

#[test]
fn le_shader_decode_comme_la_reference_sur_tous_les_codes() {
    let module = extrait(include_str!("ciel_compose.wesl"));
    for q in 0..=u16::MAX {
        let z = match executer(&module, "distance_du_code", &[V::U(u32::from(q))]) {
            V::F(z) => z,
            autre => panic!("flottant attendu : {autre:?}"),
        };
        assert_eq!(z, decoder(q), "code {q}");
    }
}

#[test]
fn deux_codes_voisins_partagent_un_mot_sans_se_toucher() {
    let calcul = extrait(include_str!("ciel_nuages.wesl"));
    let composition = extrait(include_str!("ciel_compose.wesl"));
    for (pair, impair) in [(0, 65_535), (65_535, 0), (19_200, 26_528), (12_345, 54_321)] {
        let mot = executer(&calcul, "mot_des_codes", &[V::U(pair), V::U(impair)]);
        for (x, attendu) in [(0, pair), (1, impair), (2_046, pair), (2_047, impair)] {
            let lu = executer(&composition, "code_du_mot", &[mot, V::U(x)]);
            assert_eq!(entier(lu), attendu, "colonne {x}");
        }
    }
}
