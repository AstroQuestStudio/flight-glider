//! Générateur de textures haute netteté (256×256 RGBA) pour les 5 instruments Winter / vol à voile du cockpit 3D :
//! badin (`km/h` avec arcs blanc/vert/jaune/rouge), altimètre (`100 m`), variomètre (`±5 m/s`), bille et compas.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const SIZE: usize = 256;

#[derive(Clone, Copy)]
pub enum DialKind {
    Asi,
    Altimeter,
    Vario,
    Ball,
    Compass,
}

struct Canvas {
    px: Vec<u8>,
}

impl Canvas {
    fn new(bg: [u8; 4]) -> Self {
        let mut px = vec![0u8; SIZE * SIZE * 4];
        for chunk in px.chunks_exact_mut(4) {
            chunk.copy_from_slice(&bg);
        }
        Self { px }
    }

    fn blend_pixel(&mut self, x: i32, y: i32, col: [u8; 4]) {
        if x < 0 || y < 0 || x >= SIZE as i32 || y >= SIZE as i32 {
            return;
        }
        let idx = ((y as usize) * SIZE + (x as usize)) * 4;
        let a = col[3] as f32 / 255.0;
        let inv = 1.0 - a;
        for c in 0..3 {
            self.px[idx + c] = (self.px[idx + c] as f32 * inv + col[c] as f32 * a) as u8;
        }
        self.px[idx + 3] = 255;
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, col: [u8; 4]) {
        let r2 = r * r;
        let x0 = (cx - r - 1.0).floor() as i32;
        let x1 = (cx + r + 1.0).ceil() as i32;
        let y0 = (cy - r - 1.0).floor() as i32;
        let y1 = (cy + r + 1.0).ceil() as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                if dx * dx + dy * dy <= r2 {
                    self.blend_pixel(x, y, col);
                }
            }
        }
    }

    fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, col: [u8; 4]) {
        let steps = ((x1 - x0).hypot(y1 - y0) * 2.0).ceil().max(1.0) as i32;
        let half_w = width * 0.5;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = x0 + (x1 - x0) * t;
            let y = y0 + (y1 - y0) * t;
            self.fill_circle(x, y, half_w, col);
        }
    }

    fn draw_arc(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        deg_start: f32,
        deg_end: f32,
        width: f32,
        col: [u8; 4],
    ) {
        let steps = 120;
        let mut prev: Option<(f32, f32)> = None;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let deg = deg_start + (deg_end - deg_start) * t;
            // 0° en haut (12h), sens horaire en degrés -> angle écran (x droite, y bas).
            let rad = (deg - 90.0).to_radians();
            let px = cx + rad.cos() * r;
            let py = cy + rad.sin() * r;
            if let Some((lx, ly)) = prev {
                self.draw_line(lx, ly, px, py, width, col);
            }
            prev = Some((px, py));
        }
    }

    fn draw_tick(
        &mut self,
        cx: f32,
        cy: f32,
        deg: f32,
        r_in: f32,
        r_out: f32,
        w: f32,
        col: [u8; 4],
    ) {
        let rad = (deg - 90.0).to_radians();
        let c = rad.cos();
        let s = rad.sin();
        self.draw_line(
            cx + c * r_in,
            cy + s * r_in,
            cx + c * r_out,
            cy + s * r_out,
            w,
            col,
        );
    }

    fn into_image(self) -> Image {
        Image::new(
            Extent3d {
                width: SIZE as u32,
                height: SIZE as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            self.px,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }
}

/// Construit la texture 256×256 d'un cadran Winter réaliste.
pub fn build_dial_image(kind: DialKind) -> Image {
    let mut c = Canvas::new([11, 13, 18, 255]);
    let mid = SIZE as f32 * 0.5;
    // Lunette extérieure sombre + fond mat cadran.
    c.fill_circle(mid, mid, 124.0, [28, 30, 35, 255]);
    c.fill_circle(mid, mid, 114.0, [11, 13, 18, 255]);

    let white = [240, 242, 245, 255];
    let dim_white = [175, 182, 192, 255];
    let green = [48, 196, 88, 255];
    let yellow = [235, 196, 36, 255];
    let red = [225, 52, 42, 255];
    let orange = [242, 128, 36, 255];

    match kind {
        DialKind::Asi => {
            // Arcs de vitesse (0° = 0 km/h en haut, 320° = 280 km/h).
            c.draw_arc(mid, mid, 94.0, 74.0, 126.0, 6.0, white);
            c.draw_arc(mid, mid, 101.0, 86.0, 206.0, 7.0, green);
            c.draw_arc(mid, mid, 101.0, 206.0, 286.0, 7.0, yellow);
            for i in 0..=24 {
                let deg = 24.0 + i as f32 * 12.0;
                if i % 2 == 0 {
                    c.draw_tick(mid, mid, deg, 82.0, 106.0, 3.0, white);
                } else {
                    c.draw_tick(mid, mid, deg, 90.0, 106.0, 1.8, dim_white);
                }
            }
            // Trait rouge VNE.
            c.draw_tick(mid, mid, 286.0, 76.0, 109.0, 4.5, red);
            c.fill_circle(mid, mid, 10.0, [34, 36, 42, 255]);
        }
        DialKind::Altimeter => {
            // 10 graduations principales (0..9 × 100 m) + 50 sous-graduations.
            for i in 0..50 {
                let deg = i as f32 * (360.0 / 50.0);
                if i % 5 == 0 {
                    c.draw_tick(mid, mid, deg, 80.0, 108.0, 3.4, white);
                } else {
                    c.draw_tick(mid, mid, deg, 94.0, 108.0, 1.8, dim_white);
                }
            }
            // Fenêtre Kollsman (1013 hPa) en bas.
            for y in 168..194 {
                for x in 104..152 {
                    c.blend_pixel(x, y, [24, 28, 36, 255]);
                }
            }
            c.draw_line(104.0, 168.0, 152.0, 168.0, 2.0, dim_white);
            c.draw_line(104.0, 194.0, 152.0, 194.0, 2.0, dim_white);
            c.fill_circle(mid, mid, 10.0, [34, 36, 42, 255]);
        }
        DialKind::Vario => {
            // 0 m/s à gauche (270°), +5 m/s en haut à droite, −5 m/s en bas à droite.
            c.draw_arc(mid, mid, 102.0, 270.0, 410.0, 5.0, green);
            c.draw_arc(mid, mid, 102.0, 130.0, 270.0, 5.0, orange);
            for step in -10..=10 {
                let deg = 270.0 + step as f32 * 14.0;
                if step % 2 == 0 {
                    c.draw_tick(mid, mid, deg, 82.0, 108.0, 3.2, white);
                } else {
                    c.draw_tick(mid, mid, deg, 92.0, 108.0, 1.8, dim_white);
                }
            }
            c.fill_circle(mid, mid, 10.0, [34, 36, 42, 255]);
        }
        DialKind::Ball => {
            // Tube d'inclinomètre blanc/vert pâle avec deux repères noirs et bille centrée.
            c.draw_arc(
                mid,
                mid - 120.0,
                165.0,
                155.0,
                205.0,
                22.0,
                [225, 232, 220, 255],
            );
            c.fill_circle(mid, mid + 44.0, 10.0, [18, 20, 24, 255]);
            c.draw_line(
                mid - 15.0,
                mid + 30.0,
                mid - 15.0,
                mid + 58.0,
                2.6,
                [25, 25, 28, 255],
            );
            c.draw_line(
                mid + 15.0,
                mid + 30.0,
                mid + 15.0,
                mid + 58.0,
                2.6,
                [25, 25, 28, 255],
            );
        }
        DialKind::Compass => {
            for i in 0..24 {
                let deg = i as f32 * (360.0 / 24.0);
                let col = if i == 0 { red } else { white };
                if i % 6 == 0 {
                    c.draw_tick(mid, mid, deg, 74.0, 108.0, 4.0, col);
                } else if i % 2 == 0 {
                    c.draw_tick(mid, mid, deg, 86.0, 108.0, 2.4, white);
                } else {
                    c.draw_tick(mid, mid, deg, 96.0, 108.0, 1.5, dim_white);
                }
            }
            // Ligne de foi verticale orange.
            c.draw_line(mid, mid - 98.0, mid, mid - 65.0, 3.0, orange);
            c.fill_circle(mid, mid, 9.0, [34, 36, 42, 255]);
        }
    }

    let _ = TAU;
    c.into_image()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dial_images_are_valid_256_rgba() {
        for kind in [
            DialKind::Asi,
            DialKind::Altimeter,
            DialKind::Vario,
            DialKind::Ball,
            DialKind::Compass,
        ] {
            let img = build_dial_image(kind);
            assert_eq!(img.width(), 256);
            assert_eq!(img.height(), 256);
            assert_eq!(img.data.as_ref().map(|d| d.len()), Some(256 * 256 * 4));
        }
    }
}
