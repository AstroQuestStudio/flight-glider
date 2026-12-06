// Nuage volumétrique : lancer de rayons dans une ellipsoïde de densité (bruit fractal), éclairé par le soleil.
// Le cube porté par le maillage donne l'emplacement et les demi-axes (colonnes de la matrice du modèle).
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::view;

struct Params {
    // xyz : direction du soleil (monde, vers le soleil) ; w : durée (s) pour l'animation.
    sun: vec4<f32>,
    // x : nombre de pas, y : opacité (extinction), z : distance de brume (m), w : style (0 = ancien rendu en disque lisse,
    // 1 = cumulus : sommet bombé et bords érodés, dessous plus sombre, ombres plus marquées ; 2 = cumulus à bourgeons :
    // union lissée de six boules de graine stable, le chou-fleur au lieu d'un ellipsoïde).
    tune: vec4<f32>,
    // x : force de la diffusion multiple (0 = diffusion simple d'avant), y : force de la phase vers l'avant (liseré argenté,
    // 0 = éclairage isotrope d'avant), zw : réservés.
    extra: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: Params;

// Lobe vers l'avant de Henyey-Greenstein (g = 0,5) ramené à 1 pour une diffusion latérale (cos = 0) : la lumière du soleil
// qui traverse le nuage vers l'observateur est renforcée quand on regarde près du soleil (liseré argenté des bords), et
// légèrement affaiblie à contre-jour (cos < 0). Vaut 1 de côté, 11,2 face au soleil, 0,41 dos au soleil.
fn forward_lobe(cos_t: f32) -> f32 {
    return (0.75 / pow(1.25 - cos_t, 1.5)) / 0.5367;
}

fn hash13(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash13(i + vec3(0.0, 0.0, 0.0)), hash13(i + vec3(1.0, 0.0, 0.0)), u.x);
    let b = mix(hash13(i + vec3(0.0, 1.0, 0.0)), hash13(i + vec3(1.0, 1.0, 0.0)), u.x);
    let c = mix(hash13(i + vec3(0.0, 0.0, 1.0)), hash13(i + vec3(1.0, 0.0, 1.0)), u.x);
    let d = mix(hash13(i + vec3(0.0, 1.0, 1.0)), hash13(i + vec3(1.0, 1.0, 1.0)), u.x);
    return mix(mix(a, b, u.y), mix(c, d, u.y), u.z);
}

fn billow(p: vec3<f32>) -> f32 {
    return 1.0 - abs(noise3(p) * 2.0 - 1.0);
}

fn fbm(p: vec3<f32>) -> f32 {
    let base = 0.52 * noise3(p) + 0.28 * noise3(p * 2.07 + 11.7) + 0.14 * noise3(p * 4.19 + 5.3);
    let puff = billow(p * 1.65 + vec3(3.1, 7.4, 1.9));
    return mix(base, puff, 0.34);
}

fn bayer4(px: vec2<f32>) -> f32 {
    let x = i32(px.x) & 3;
    let y = i32(px.y) & 3;
    let idx = x + y * 4;
    let m = array<f32, 16>(
        0.0 / 16.0, 8.0 / 16.0, 2.0 / 16.0, 10.0 / 16.0,
        12.0 / 16.0, 4.0 / 16.0, 14.0 / 16.0, 6.0 / 16.0,
        3.0 / 16.0, 11.0 / 16.0, 1.0 / 16.0, 9.0 / 16.0,
        15.0 / 16.0, 7.0 / 16.0, 13.0 / 16.0, 5.0 / 16.0,
    );
    return m[idx];
}

// Bourgeons d'un nuage : centre (xyz) et rayon (w) de six boules, tirés de la graine STABLE du nuage (donc fixes pendant sa
// vie). Les centres restent dans le tiers supérieur de l'ellipsoïde (la base du nuage est plate).
fn make_buds(seed: vec3<f32>) -> array<vec4<f32>, 6> {
    var buds: array<vec4<f32>, 6>;
    for (var k = 0; k < 6; k++) {
        let kf = f32(k);
        let hx = hash13(seed + vec3(kf * 3.7, 1.0, 2.0));
        let hy = hash13(seed + vec3(4.0, kf * 5.3, 6.0));
        let hz = hash13(seed + vec3(7.0, 8.0, kf * 2.9));
        let hr = hash13(seed + vec3(kf, kf * 1.7, 9.0));
        buds[k] = vec4((hx * 2.0 - 1.0) * 0.50, 0.06 + hy * 0.22, (hz * 2.0 - 1.0) * 0.50, 0.36 + 0.20 * hr);
    }
    return buds;
}

// Un bourgeon : 1 au cœur, 0 hors du rayon, boule légèrement aplatie en hauteur.
fn bud_one(p: vec3<f32>, b: vec4<f32>) -> f32 {
    return 1.0 - smoothstep(0.3 * b.w, b.w, length((p - b.xyz) * vec3(1.0, 1.15, 1.0)));
}

// Forme en bourgeons (0..1) : maximum des six boules. Déroulé à indices constants (une indexation dynamique d'un tableau
// ralentissait fortement le shader : mesuré −33 % d'images par seconde avec la boucle).
fn bud_shape(p: vec3<f32>, buds: array<vec4<f32>, 6>) -> f32 {
    var s = bud_one(p, buds[0]);
    s = max(s, bud_one(p, buds[1]));
    s = max(s, bud_one(p, buds[2]));
    s = max(s, bud_one(p, buds[3]));
    s = max(s, bud_one(p, buds[4]));
    s = max(s, bud_one(p, buds[5]));
    return s;
}

// Densité au point p (espace de l'ellipsoïde unité), graine propre à chaque nuage, bourgeons précalculés.
fn density(p: vec3<f32>, seed: vec3<f32>, buds: array<vec4<f32>, 6>) -> f32 {
    // Sortie rapide hors de la base plate ou de l'enveloppe : évite d'évaluer le fbm 3D dans le vide (~50 % plus rapide).
    if p.y < -0.50 {
        return 0.0;
    }
    let st = min(params.tune.w, 1.0);
    let bud = clamp(params.tune.w - 1.0, 0.0, 1.0);
    let r = length(vec3(p.x, p.y * mix(1.15, 0.8, st), p.z));
    let core = 1.0 - smoothstep(0.25, 1.0, r);
    var shape = core;
    if bud > 0.0 {
        shape = mix(core, max(bud_shape(p, buds), core * 0.55), bud);
    }
    if shape < 0.02 {
        return 0.0;
    }
    let n = fbm(p * mix(2.4, 3.4, st) + seed + vec3(0.0, 0.0, params.sun.w * 0.015));
    // Base plate : le nuage ne descend pas sous le niveau de condensation.
    let flat_base = smoothstep(-0.50, -0.30, p.y);
    return max(0.0, shape * mix(1.9, 1.75, st) - (1.0 - n) * mix(1.25, 1.55, st)) * flat_base;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let m = mesh_functions::get_world_from_local(in.instance_index);
    let center = m[3].xyz;
    let radii = vec3(length(m[0].xyz), length(m[1].xyz), length(m[2].xyz)) * 0.5;
    let ro = view.world_position;
    let rd = normalize(in.world_position.xyz - ro);

    // Intersection rayon / sphère unité dans l'espace de l'ellipsoïde.
    let o = (ro - center) / radii;
    let d = rd / radii;
    let a = dot(d, d);
    let b = dot(o, d);
    let c = dot(o, o) - 1.0;
    let disc = b * b - a * c;
    if disc <= 0.0 {
        discard;
    }
    let sq = sqrt(disc);
    let t0 = max((-b - sq) / a, 0.0);
    let t1 = (-b + sq) / a;
    if t1 <= t0 {
        discard;
    }

    // Graine STABLE par nuage : l'angle de rotation autour de Y (tiré de l'identifiant du nuage) se lit dans la première
    // colonne de la matrice. Une graine tirée de la position du centre changerait à chaque pas de dérive du nuage et le
    // ferait « se régénérer » en permanence.
    let theta = atan2(-m[0].z, m[0].x);
    let seed = vec3(theta * 7.3 + 3.0, theta * 3.1 + 17.0, theta * 5.7 + 31.0);
    let cos_sun = dot(rd, normalize(params.sun.xyz));
    let buds = make_buds(seed);
    let dist = length(center - ro);
    // Pas adaptatifs selon la distance : 100 % des pas de près, ~45 % à > 30 km pour +35-45 % de FPS nuages sans perte visible.
    let base_steps = max(4.0, params.tune.x);
    let steps = i32(mix(base_steps, max(4.0, base_steps * 0.38), smoothstep(5000.0, 26000.0, dist)));
    let dt = (t1 - t0) / f32(steps);
    // Direction du soleil dans l'espace de l'ellipsoïde.
    let sun_u = normalize(params.sun.xyz / radii);
    let sigma = params.tune.y;

    var trans = 1.0;
    var col = vec3(0.0);
    // Décalage ordonné 4×4 (Bayer) du premier pas : supprime les stries sans bruit granuleux.
    var t = t0 + dt * bayer4(in.position.xy);
    for (var i = 0; i < steps; i++) {
        let p = o + d * t;
        let dens = density(p, seed, buds);
        if dens > 0.005 {
            // Ombre vers le soleil : 2 échantillons de près, 1 seul au-delà de 18 km pour doubler la cadence sur Iris Xe.
            let occ_near = density(p + sun_u * 0.20, seed, buds);
            let occ_far = select(0.0, density(p + sun_u * 0.52, seed, buds), dist < 18000.0);
            let occl = select(occ_near * 2.1, occ_near + occ_far * 1.45, dist < 18000.0);
            let lit_style = min(params.tune.w, 1.0);
            let kx = mix(2.4, 3.4, lit_style);
            var sun_light = exp(-occl * kx);
            if params.extra.x > 0.0 {
                let s2 = exp(-occl * kx * 0.48);
                let s3 = exp(-occl * kx * 0.22);
                sun_light = mix(sun_light, (sun_light + 0.52 * s2 + 0.28 * s3) / 1.80, params.extra.x);
            }
            // Effet Beer-Powder + chaleur du soleil bas + base de cumulus contrastée.
            let powder = 1.0 - 0.58 * exp(-dens * 3.4);
            let up = smoothstep(-0.45, 0.55, p.y);
            let amb = mix(mix(vec3(0.42, 0.50, 0.68), vec3(0.32, 0.40, 0.56), lit_style), vec3(0.84, 0.90, 0.98), up);
            let sun_warmth = mix(vec3(1.0, 0.72, 0.48), vec3(1.0, 0.97, 0.90), clamp(params.sun.y * 3.2, 0.0, 1.0));
            let back_lobe = 0.22 * exp(-(1.0 + cos_sun) * 2.4);
            let phase = 1.0 + params.extra.y * (0.28 * (forward_lobe(cos_sun) - 1.0) + back_lobe);
            let lit = amb * 0.50 + sun_warmth * sun_light * powder * 1.32 * min(phase, 3.2);
            let step_ext = dens * sigma * dt;
            let a_step = 1.0 - exp(-step_ext);
            col += trans * a_step * lit;
            trans *= 1.0 - a_step;
            if trans < 0.02 {
                break;
            }
        }
        t += dt;
    }
    let alpha = 1.0 - trans;
    if alpha < 0.003 {
        discard;
    }
    // Brume de distance : le nuage lointain se fond dans l'horizon du dôme atmosphérique (`dist` déjà calculé).
    let haze = 1.0 - exp(-pow(dist / params.tune.z, 2.0));
    col = mix(col, vec3(0.70, 0.80, 0.92) * alpha, haze);
    return vec4(col, alpha);
}