//! Écran de navigation LX9000 / Flarm actif dans le cockpit 3D : carte déroulante orientée cap,
//! échos thermiques en direct, vecteur vent, trafic remorqueur/Flarm et finesse instantanée.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::Clock;
use crate::scene::{CamMode, GliderRoot};

const SIZE: usize = 256;

/// Dans un cockpit fidèle, place de l'écran par rapport à l'œil avant : sur le rebord gauche, à côté du tableau de bord et
/// sous l'horizon, comme un support de verrière.
const SUR_LE_REBORD: Vec3 = Vec3::new(-0.27, -0.20, -0.60);

#[derive(Resource)]
pub struct Lx9000Screen {
    pub image: Handle<Image>,
    pub timer: f32,
    pub range_km: f64,
}

#[derive(Component)]
pub struct Lx9000Mesh;

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    glider: Query<Entity, With<GliderRoot>>,
) {
    let data = vec![12u8; SIZE * SIZE * 4];
    let mut img = Image::new(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = bevy::image::ImageSampler::linear();
    let handle = images.add(img);

    let mat = materials.add(StandardMaterial {
        base_color_texture: Some(handle.clone()),
        emissive: LinearRgba::rgb(0.85, 0.92, 1.0),
        emissive_texture: Some(handle.clone()),
        unlit: true,
        ..default()
    });
    let quad = meshes.add(Rectangle::new(0.14, 0.105));
    let screen = commands
        .spawn((
            Lx9000Mesh,
            crate::cockpit_view::ClickableControl {
                action: crate::cockpit_view::CockpitClickAction::LxZoomNext,
                radius_m: 0.085,
                label_fr: "Écran navigateur · Zoom carte [Clic]",
            },
            Mesh3d(quad),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, 0.23, -1.28).with_rotation(Quat::from_rotation_x(-0.22)),
            Visibility::Hidden,
        ))
        .id();
    // Boîtier et pied : l'écran est un instrument monté, pas une image en l'air.
    let noir = materials.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.03, 0.035),
        perceptual_roughness: 0.6,
        ..default()
    });
    let boitier = meshes.add(Cuboid::new(0.154, 0.119, 0.022));
    let pied = meshes.add(Cylinder::new(0.008, 0.09));
    commands.entity(screen).with_children(|p| {
        p.spawn((
            Mesh3d(boitier),
            MeshMaterial3d(noir.clone()),
            Transform::from_xyz(0.0, 0.0, -0.013),
        ));
        p.spawn((
            Mesh3d(pied),
            MeshMaterial3d(noir),
            Transform::from_xyz(0.0, -0.10, -0.015),
        ));
    });
    if let Ok(root) = glider.single() {
        commands.entity(root).add_child(screen);
    }
    commands.insert_resource(Lx9000Screen {
        image: handle,
        timer: 0.0,
        range_km: 5.5,
    });
}

fn put_px(buf: &mut [u8], x: i32, y: i32, rgba: [u8; 4]) {
    if (0..SIZE as i32).contains(&x) && (0..SIZE as i32).contains(&y) {
        let i = (y as usize * SIZE + x as usize) * 4;
        buf[i..i + 4].copy_from_slice(&rgba);
    }
}

fn draw_circle(buf: &mut [u8], cx: i32, cy: i32, r: i32, rgba: [u8; 4], fill: bool) {
    for dy in -r..=r {
        for dx in -r..=r {
            let d2 = dx * dx + dy * dy;
            if fill {
                if d2 <= r * r {
                    put_px(buf, cx + dx, cy + dy, rgba);
                }
            } else if (d2 - r * r).abs() <= r.max(1) {
                put_px(buf, cx + dx, cy + dy, rgba);
            }
        }
    }
}

fn draw_line(buf: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, rgba: [u8; 4]) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let x = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
        let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
        put_px(buf, x, y, rgba);
    }
}

fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [0x3E, 0x51, 0x49, 0x45, 0x3E],
        '1' => [0x00, 0x42, 0x7F, 0x40, 0x00],
        '2' => [0x42, 0x61, 0x51, 0x49, 0x46],
        '3' => [0x21, 0x41, 0x45, 0x4B, 0x31],
        '4' => [0x18, 0x14, 0x12, 0x7F, 0x10],
        '5' => [0x27, 0x45, 0x45, 0x45, 0x39],
        '6' => [0x3C, 0x4A, 0x49, 0x49, 0x30],
        '7' => [0x01, 0x71, 0x09, 0x05, 0x03],
        '8' => [0x36, 0x49, 0x49, 0x49, 0x36],
        '9' => [0x06, 0x49, 0x49, 0x29, 0x1E],
        '+' => [0x08, 0x08, 0x3E, 0x08, 0x08],
        '-' => [0x08, 0x08, 0x08, 0x08, 0x08],
        '.' => [0x00, 0x60, 0x60, 0x00, 0x00],
        '/' => [0x20, 0x10, 0x08, 0x04, 0x02],
        ':' => [0x00, 0x36, 0x36, 0x00, 0x00],
        'L' => [0x7F, 0x40, 0x40, 0x40, 0x40],
        'X' => [0x63, 0x14, 0x08, 0x14, 0x63],
        'F' => [0x7F, 0x09, 0x09, 0x09, 0x01],
        'D' => [0x7F, 0x41, 0x41, 0x22, 0x1C],
        'A' => [0x7E, 0x11, 0x11, 0x11, 0x7E],
        'K' => [0x7F, 0x08, 0x14, 0x22, 0x41],
        'M' => [0x7F, 0x02, 0x0C, 0x02, 0x7F],
        'V' => [0x1F, 0x20, 0x40, 0x20, 0x1F],
        'N' => [0x7F, 0x04, 0x08, 0x10, 0x7F],
        _ => [0x00; 5],
    }
}

fn draw_text(buf: &mut [u8], x: i32, y: i32, text: &str, rgba: [u8; 4], scale: i32) {
    let mut cx = x;
    for ch in text.chars() {
        let g = glyph(ch);
        for (col_idx, bits) in g.iter().enumerate() {
            for row in 0..7 {
                if (bits >> row) & 1 != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            put_px(
                                buf,
                                cx + col_idx as i32 * scale + sx,
                                y + row * scale + sy,
                                rgba,
                            );
                        }
                    }
                }
            }
        }
        cx += 6 * scale;
    }
}

/// Rastérise la vue tactique LX9000 / Flarm (256×256 RGBA8).
pub fn rasterize_lx9000(
    pos_x: f64,
    pos_y: f64,
    heading_rad: f64,
    airspeed_ms: f64,
    vario_ms: f64,
    wind_xy: (f64, f64),
    thermals: &[(f64, f64, f64)],
    tow_xy: Option<(f64, f64)>,
) -> Vec<u8> {
    let mut buf = vec![0u8; SIZE * SIZE * 4];
    for p in buf.as_chunks_mut::<4>().0 {
        *p = [9, 17, 29, 255];
    }
    let cx = SIZE as i32 / 2;
    let cy = SIZE as i32 / 2 + 4;
    let range_m = 5_000.0;
    let px_per_m = 94.0 / range_m;

    // Anneaux de distance 2,5 km et 5 km + cadre.
    draw_circle(&mut buf, cx, cy, 47, [26, 48, 76, 255], false);
    draw_circle(&mut buf, cx, cy, 94, [38, 72, 112, 255], false);
    draw_line(&mut buf, cx - 94, cy, cx + 94, cy, [20, 38, 60, 255]);
    draw_line(&mut buf, cx, cy - 94, cx, cy + 94, [20, 38, 60, 255]);

    // Rotation monde -> repère cap planeur (avant vers le haut = -Y écran).
    let (sh, ch) = heading_rad.sin_cos();
    let to_screen = |wx: f64, wy: f64| -> (i32, i32) {
        let dx = wx - pos_x;
        let dy = wy - pos_y;
        // Avant du planeur = (sin h, cos h), droite = (cos h, -sin h).
        let right = dx * ch - dy * sh;
        let fwd = dx * sh + dy * ch;
        (
            cx + (right * px_per_m).round() as i32,
            cy - (fwd * px_per_m).round() as i32,
        )
    };

    // Échos thermiques en direct.
    for &(tx, ty, w) in thermals {
        let (sx, sy) = to_screen(tx, ty);
        let col = if w >= 3.0 {
            [255, 110, 45, 255]
        } else if w >= 1.5 {
            [250, 200, 60, 255]
        } else {
            [70, 210, 140, 255]
        };
        draw_circle(&mut buf, sx, sy, 5, col, true);
    }

    // Trafic Flarm / remorqueur.
    if let Some((tx, ty)) = tow_xy {
        let (sx, sy) = to_screen(tx, ty);
        draw_circle(&mut buf, sx, sy, 4, [110, 215, 255, 255], false);
        put_px(&mut buf, sx, sy, [255, 255, 255, 255]);
    }

    // Planeur au centre.
    draw_line(
        &mut buf,
        cx - 9,
        cy + 2,
        cx + 9,
        cy + 2,
        [255, 255, 255, 255],
    );
    draw_line(&mut buf, cx, cy - 8, cx, cy + 8, [255, 255, 255, 255]);
    draw_line(
        &mut buf,
        cx - 4,
        cy + 7,
        cx + 4,
        cy + 7,
        [255, 255, 255, 255],
    );

    // Vecteur vent en haut à droite.
    let w_right = wind_xy.0 * ch - wind_xy.1 * sh;
    let w_fwd = wind_xy.0 * sh + wind_xy.1 * ch;
    let wmag = (w_right * w_right + w_fwd * w_fwd).sqrt().max(0.1);
    let len = (wmag * 1.4).clamp(4.0, 14.0);
    let wx0 = SIZE as i32 - 22;
    let wy0 = 26;
    draw_circle(&mut buf, wx0, wy0, 14, [38, 72, 112, 255], false);
    draw_line(
        &mut buf,
        wx0,
        wy0,
        wx0 + (w_right / wmag * len).round() as i32,
        wy0 - (w_fwd / wmag * len).round() as i32,
        [100, 210, 255, 255],
    );

    // En-tête LX9000 + données numériques.
    draw_text(
        &mut buf,
        10,
        8,
        "NAVIGATEUR TRAFIC",
        [110, 200, 255, 255],
        1,
    );
    let kmh = (airspeed_ms * 3.6).round() as i32;
    let ld = if vario_ms < -0.15 {
        ((airspeed_ms / -vario_ms).round() as i32).clamp(1, 99)
    } else {
        99
    };
    let foot = format!("V:{kmh}  LD:{ld}  {:+.1}", vario_ms);
    draw_text(
        &mut buf,
        10,
        SIZE as i32 - 18,
        &foot,
        [240, 248, 255, 255],
        1,
    );
    buf
}

/// Thermiques que le planeur a réellement traversés : un instrument ne connaît pas ceux qu'il n'a pas rencontrés.
/// Le relevé vient du vario compensé ; deux montées à moins de 300 m sont le même thermique.
#[derive(Default)]
pub struct Trouvees {
    points: Vec<(f64, f64, f64)>,
    dernier: f64,
}

impl Trouvees {
    const SEUIL: f64 = 0.8;
    const FUSION_M: f64 = 300.0;
    const MAX: usize = 12;

    pub fn noter(&mut self, x: f64, y: f64, te_vario: f64, t: f64) {
        if t < self.dernier {
            self.points.clear();
        }
        self.dernier = t;
        if te_vario < Self::SEUIL {
            return;
        }
        match self
            .points
            .iter()
            .position(|p| (p.0 - x).hypot(p.1 - y) < Self::FUSION_M)
        {
            // Le centre retenu est celui de la meilleure montée.
            Some(i) if te_vario > self.points[i].2 => self.points[i] = (x, y, te_vario),
            Some(_) => {}
            None => {
                if self.points.len() == Self::MAX {
                    self.points.remove(0);
                }
                self.points.push((x, y, te_vario));
            }
        }
    }

    pub fn thermiques(&self) -> Vec<(f64, f64, f64)> {
        self.points.clone()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    clock: Res<Clock>,
    mode: Res<CamMode>,
    inst: Option<Res<crate::Instruments>>,
    mut screen: Option<ResMut<Lx9000Screen>>,
    mut images: ResMut<Assets<Image>>,
    oeil: Option<Res<crate::cockpit_view::OeilCockpit>>,
    mut q: Query<(&mut Visibility, &mut Transform), With<Lx9000Mesh>>,
    mut trouvees: Local<Trouvees>,
) {
    let visible = *mode == CamMode::Cockpit;
    for (mut v, mut t) in &mut q {
        if let Some(oeil) = &oeil {
            let place = oeil.avant + SUR_LE_REBORD;
            // Tourné vers l'œil.
            let voulue = Transform::from_translation(place).looking_to(place - oeil.avant, Vec3::Y);
            if t.translation != voulue.translation {
                *t = voulue;
            }
        }
        *v = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if !visible {
        return;
    }
    let Some(ref mut scr) = screen else { return };
    if keys.just_pressed(KeyCode::BracketRight) {
        scr.range_km = match scr.range_km.round() as u32 {
            6 => 12.0,
            12 => 25.0,
            25 => 50.0,
            _ => 5.5,
        };
        scr.timer = 1.0;
    } else if keys.just_pressed(KeyCode::BracketLeft) {
        scr.range_km = match scr.range_km.round() as u32 {
            50 => 25.0,
            25 => 12.0,
            12 => 5.5,
            _ => 50.0,
        };
        scr.timer = 1.0;
    }
    trouvees.noter(
        clock.cur.pos.x,
        clock.cur.pos.y,
        clock.cur.te_vario,
        clock.cur.time,
    );
    scr.timer += time.delta_secs();
    if scr.timer < 0.25 {
        return;
    }
    scr.timer = 0.0;

    let powered = inst.as_ref().is_none_or(|i| i.0.bus.alive());
    if !powered {
        let mut off = vec![0u8; SIZE * SIZE * 4];
        for px in off.as_chunks_mut::<4>().0 {
            *px = [8, 10, 14, 255];
        }
        draw_text(
            &mut off,
            64,
            SIZE as i32 / 2 - 4,
            "BAT OFF",
            [150, 70, 70, 255],
            2,
        );
        if let Some(mut img) = images.get_mut(&scr.image) {
            img.data = Some(off);
        }
        return;
    }

    let s = &clock.cur;
    let atmo = &clock.sim.atmo;
    let thermals = trouvees.thermiques();
    let gh = clock.sim.ground.height(s.pos.x, s.pos.y);
    let wind = atmo.mean_wind((s.pos.z - gh).max(0.0));
    let tow_xy = s.tow.as_ref().map(|t| (t.tug_pos.x, t.tug_pos.y));
    let heading = s.vel.x.atan2(s.vel.y);
    let mut rgba = rasterize_lx9000(
        s.pos.x, s.pos.y, heading, s.airspeed, s.te_vario, wind, &thermals, tow_xy,
    );
    if let Some(inst) = inst.as_ref() {
        let st = &inst.0;
        let top = format!(
            "QNH{:.0} {:.1}V MC{:.1}",
            st.altimeter.qnh_hpa, st.bus.voltage_v, st.mc_ms
        );
        draw_text(&mut rgba, 8, 22, &top, [170, 220, 255, 255], 1);
        let vhf = fg_avionique::instruments::VhfRadio::format_mhz(st.radio.active_khz);
        let fl = match st.flarm.level {
            fg_avionique::instruments::FlarmAlertLevel::Alarm => {
                ("TRAFIC ALARME", [255, 65, 65, 255])
            }
            fg_avionique::instruments::FlarmAlertLevel::Alert => {
                ("TRAFIC ALERTE", [255, 165, 50, 255])
            }
            fg_avionique::instruments::FlarmAlertLevel::Advisory => {
                ("TRAFIC PRESENT", [240, 225, 90, 255])
            }
            _ => ("TRAFIC OK", [90, 220, 145, 255]),
        };
        draw_text(
            &mut rgba,
            8,
            SIZE as i32 - 32,
            &vhf,
            [180, 210, 240, 255],
            1,
        );
        draw_text(&mut rgba, 96, SIZE as i32 - 32, fl.0, fl.1, 1);
    }
    if let Some(mut img) = images.get_mut(&scr.image) {
        img.data = Some(rgba);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seules_les_montees_vecues_sont_relevees() {
        let mut t = Trouvees::default();
        t.noter(0.0, 0.0, 0.2, 1.0);
        assert!(t.thermiques().is_empty());
        t.noter(0.0, 0.0, 1.2, 2.0);
        t.noter(100.0, 0.0, 2.5, 3.0);
        t.noter(2_000.0, 0.0, 1.0, 4.0);
        assert_eq!(t.thermiques(), [(100.0, 0.0, 2.5), (2_000.0, 0.0, 1.0)]);
        t.noter(0.0, 0.0, 0.0, 0.5);
        assert!(t.thermiques().is_empty(), "un nouveau vol repart de zéro");
    }

    #[test]
    fn lx9000_rasterize_produit_taille_exacte_et_pixels_actifs() {
        let img = rasterize_lx9000(
            0.0,
            0.0,
            0.0,
            28.0,
            1.4,
            (4.0, 2.0),
            &[(500.0, 1200.0, 2.8)],
            Some((0.0, 400.0)),
        );
        assert_eq!(img.len(), SIZE * SIZE * 4);
        assert!(img.as_chunks::<4>().0.iter().any(|p| p[0] > 200));
    }
}
