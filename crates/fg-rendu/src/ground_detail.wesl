// Détail fin du sol : la photo aérienne (3 m à 0,5 m par pixel) donne la couleur et la classe du sol, ce shader ajoute les
// détails plus fins que la photo (brins d'herbe, sillons de cultures, mottes, gravillons), calculés par bruit à partir de
// la position dans le monde. Aucun octet de texture en plus. Le détail s'efface avec la distance et chaque octave
// s'efface quand sa longueur d'onde approche la taille d'un pixel (pas de scintillement).
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT;
import bevy_pbr::render::mesh_view_bindings::view;

struct Detail {
    // x : force du détail (0 = coupé), y : distance (m) où il commence à s'effacer, z : distance où il a disparu, w : réservé.
    tune: vec4<f32>,
    // xy : origine de rendu en repère local (m, est puis nord), ramenée modulo 8192 ; zw : réservé.
    origin: vec4<f32>,
    // xy : direction horizontale du soleil (est, nord), de longueur 1 − sin(hauteur) (soleil bas = 1, au zénith = 0) ; zw : réservé.
    sun: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> detail: Detail;

fn hash12(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash12(i);
    let b = hash12(i + vec2<f32>(1.0, 0.0));
    let c = hash12(i + vec2<f32>(0.0, 1.0));
    let d = hash12(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Bruit fractal centré (environ -1 à 1) à partir de la fréquence de base `f0` (cycles par mètre) ; `fw` est la taille
// d'un pixel au sol (m) : une octave dont la fréquence dépasse 0,6 cycle par pixel est éteinte.
fn fbm(p: vec2<f32>, f0: f32, octaves: i32, fw: f32) -> f32 {
    var amp = 0.5;
    var f = f0;
    var sum = 0.0;
    var norm = 0.0;
    for (var i = 0; i < octaves; i = i + 1) {
        let w = clamp(1.0 - f * fw * 1.6, 0.0, 1.0);
        sum += (vnoise(p * f) - 0.5) * 2.0 * amp * w;
        norm += amp;
        f *= 2.03;
        amp *= 0.5;
    }
    return sum / norm;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );

    var rgb = pbr_input.material.base_color.rgb;
    let world = in.world_position.xyz;
    let dist = distance(world, view.world_position);
    let fade = 1.0 - smoothstep(detail.tune.y, detail.tune.z, dist);
    if detail.tune.x > 0.0 && fade > 0.0 {
        // Repère local (est, nord) : indépendant de l'origine flottante du rendu.
        let p = vec2<f32>(world.x + detail.origin.x, -world.z + detail.origin.y);
        let fw = max(length(fwidth(p)), 1.0e-4);

        // Classe du sol d'après la couleur (linéaire) : verdeur, saturation, luminance.
        let lum = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        let mx = max(rgb.r, max(rgb.g, rgb.b));
        let mn = min(rgb.r, min(rgb.g, rgb.b));
        let sat = (mx - mn) / max(mx, 1.0e-4);
        let green = rgb.g - 0.5 * (rgb.r + rgb.b);
        let w_green = smoothstep(0.0, 0.04 * max(lum * 4.0, 0.2), green);
        let w_grey = 1.0 - smoothstep(0.05, 0.16, sat);
        let w_bare = (1.0 - w_green) * (1.0 - w_grey);
        let w_dark = 1.0 - smoothstep(0.015, 0.06, lum);

        // Seules les classes présentes sont calculées (les classes de sol sont groupées dans l'espace : les branches
        // restent cohérentes d'un pixel à l'autre, et le coût tombe à celui d'une ou deux classes au lieu de quatre).
        var m = 0.0;

        // Herbe et cultures : brins fins, ondulations, et sillons orientés par parcelle de 80 m.
        if w_green > 0.01 {
            let blades = fbm(p, 6.0, 3, fw);
            let swell = fbm(p, 0.35, 2, fw);
            let cell = floor(p / 80.0);
            let ang = hash12(cell) * 3.14159;
            let dir = vec2<f32>(cos(ang), sin(ang));
            let rows_on = step(0.45, hash12(cell + vec2<f32>(17.0, 3.0)));
            let rows_w = clamp(1.0 - fw * 2.5, 0.0, 1.0);
            let rows = sin(dot(p, dir) * 8.37758) * rows_on * rows_w;
            m += w_green * (0.20 * blades + 0.14 * swell + 0.07 * rows);
        }

        // Sol nu et chaumes : mottes et grains.
        if w_bare > 0.01 {
            let clods = fbm(p, 2.2, 3, fw);
            let grain = (hash12(floor(p * 28.0)) - 0.5) * clamp(1.0 - fw * 9.0, 0.0, 1.0);
            m += w_bare * (0.22 * clods + 0.16 * grain);
        }

        // Bitume, béton, toits : gravillons et taches.
        if w_grey > 0.01 {
            let gravel = (hash12(floor(p * 45.0)) - 0.5) * clamp(1.0 - fw * 14.0, 0.0, 1.0);
            let stains = fbm(p, 0.7, 2, fw);
            m += w_grey * (0.20 * gravel + 0.10 * stains);
        }

        // Sous-bois et eau sombre : peu de relief, grandes taches.
        var m_all = m;
        if w_dark > 0.01 {
            m_all = mix(m, 0.10 * fbm(p, 1.1, 2, fw), w_dark);
        }
        rgb = rgb * (1.0 + detail.tune.x * fade * m_all);

        // Ombrage de relief : le sol est cuit (sans éclairage par pixel), on fait donc sentir mottes et brins à la lumière rasante en
        // éclaircissant les pentes tournées vers le soleil et en assombrissant les autres. Gradient du bruit par différences finies
        // (4 évaluations), poids = force du relief (`tune.w`) x fondu x longueur de `sun.xy` (nul au zénith).
        if detail.tune.w > 0.0 && dot(detail.sun.xy, detail.sun.xy) > 1.0e-6 {
            let e = max(fw * 2.0, 0.12);
            let gx = fbm(p + vec2<f32>(e, 0.0), 2.5, 3, fw) - fbm(p - vec2<f32>(e, 0.0), 2.5, 3, fw);
            let gy = fbm(p + vec2<f32>(0.0, e), 2.5, 3, fw) - fbm(p - vec2<f32>(0.0, e), 2.5, 3, fw);
            let slope = -(gx * detail.sun.x + gy * detail.sun.y) / (2.0 * e);
            rgb = rgb * (1.0 + detail.tune.w * fade * clamp(slope * 0.18, -0.5, 0.5));
        }
    }

    pbr_input.material.base_color = vec4<f32>(rgb, pbr_input.material.base_color.a);
    var out: FragmentOutput;
    // Sol cuit (par défaut) : sans éclairage par pixel ; avec `--sol-pbr`, éclairage complet.
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
