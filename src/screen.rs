//! Dessin de l'ecran rond de 240 x 240 pixels. Presentation propre a Givre.
use crate::config::*;
pub const SIZE: usize = 240;
pub const FRAME: usize = SIZE * SIZE * 2;

use ab_glyph::{Font, FontVec, ScaleFont};
/// La police vient de Windows et n'est pas redistribuee.
pub struct Painter { font: Option<FontVec> }
struct Canvas(Vec<[f32; 3]>);
impl Canvas {
    fn mix(&mut self, x: i32, y: i32, c: [f32; 3], a: f32) {
        if x < 0 || y < 0 || x >= SIZE as i32 || y >= SIZE as i32 || a <= 0.0 { return; }
        let p = &mut self.0[y as usize * SIZE + x as usize];
        for i in 0..3 { p[i] += (c[i] - p[i]) * a.min(1.0); }
    }
    /// Arc de `from` a `to` (degres, 0 en haut, sens horaire).
    fn arc(&mut self, from: f32, to: f32, r: f32, w: f32, c: [f32; 3], a: f32) {
        let mid = SIZE as f32 / 2.0 - 0.5;
        let end = |deg: f32| { let (s, k) = deg.to_radians().sin_cos(); (r * s, -r * k) };
        let (e0, e1) = (end(from), end(to));
        for y in 0..SIZE as i32 { for x in 0..SIZE as i32 {
            let (dx, dy) = (x as f32 - mid, y as f32 - mid);
            let d = dx.hypot(dy);
            if (d - r).abs() > w { continue; }
            let ang = (dx.atan2(-dy).to_degrees() - from).rem_euclid(360.0);
            let dist = if ang <= to - from { (d - r).abs() } else { (dx - e0.0).hypot(dy - e0.1).min((dx - e1.0).hypot(dy - e1.1)) };
            self.mix(x, y, c, (w / 2.0 - dist + 0.5).clamp(0.0, 1.0) * a);
        } }
    }
}
fn f3(c: Rgb) -> [f32; 3] { c.map(|v| v as f32) }
fn label(s: Source) -> &'static str { match s { Source::Cpu => "CPU", Source::Gpu => "GPU", Source::Liquid => "LIQUIDE" } }
/// Part de la jauge : 20 a 60 degres pour le liquide, 30 a 95 pour les puces.
fn part(s: Source, v: f32) -> f32 { let (a, b) = if s == Source::Liquid { (20.0, 60.0) } else { (30.0, 95.0) }; ((v - a) / (b - a)).clamp(0.02, 1.0) }

impl Painter {
    pub fn new() -> Self {
        let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or(r"C:\Windows".into())).join("Fonts");
        let font = ["bahnschrift.ttf", "segoeui.ttf", "arial.ttf"].iter().find_map(|f| FontVec::try_from_vec(std::fs::read(dir.join(f)).ok()?).ok());
        Painter { font }
    }
    fn text(&self, c: &mut Canvas, s: &str, cx: f32, base: f32, px: f32, col: [f32; 3], a: f32) {
        let Some(font) = &self.font else { return };
        let f = font.as_scaled(px);
        let mut x = cx - s.chars().map(|k| f.h_advance(f.glyph_id(k))).sum::<f32>() / 2.0;
        for k in s.chars() {
            let id = f.glyph_id(k);
            if let Some(o) = font.outline_glyph(id.with_scale_and_position(px, ab_glyph::point(x, base))) {
                let b = o.px_bounds();
                o.draw(|gx, gy, v| c.mix(b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, col, v * a));
            }
            x += f.h_advance(id);
        }
    }
    /// Image en RGB 5-6-5, octet de poids fort en premier.
    pub fn draw(&self, s: &Screen, v: [Option<f32>; 2]) -> Vec<u8> {
        let mut c = Canvas(vec![f3(s.background); SIZE * SIZE]);
        let (text, c1, c2) = (f3(s.text), f3(s.colors[0]), f3(s.colors[1]));
        let num = |v: Option<f32>| v.map_or("--".into(), |v| format!("{:.0}°", v));
        if s.view == View::Single {
            c.arc(-140.0, 140.0, 104.0, 14.0, text, 0.14);
            if let Some(x) = v[0] { c.arc(-140.0, -140.0 + 280.0 * part(s.first, x), 104.0, 14.0, c1, 1.0); }
            self.text(&mut c, &num(v[0]), 126.0, 144.0, 96.0, text, 1.0);
            self.text(&mut c, label(s.first), 120.0, 184.0, 26.0, text, 0.7);
        } else {
            for (i, (src, col, cx)) in [(s.first, c1, 68.0), (s.second, c2, 172.0)].into_iter().enumerate() {
                let (from, to) = if i == 0 { (190.0, 350.0) } else { (10.0, 170.0) };
                c.arc(from, to, 108.0, 12.0, text, 0.14);
                if let Some(x) = v[i] {
                    let n = 160.0 * part(src, x);
                    if i == 0 { c.arc(from, from + n, 108.0, 12.0, col, 1.0) } else { c.arc(to - n, to, 108.0, 12.0, col, 1.0) }
                }
                self.text(&mut c, &num(v[i]), cx + 4.0, 132.0, if v[i].is_some_and(|x| x >= 99.5) { 42.0 } else { 54.0 }, text, 1.0);
                self.text(&mut c, label(src), cx, 162.0, 20.0, text, 0.7);
            }
            for y in 84..158 { c.mix(119, y, text, 0.12); c.mix(120, y, text, 0.12); }
        }
        c.0.iter().flat_map(|p| { let [r, g, b] = p.map(|v| v.round().clamp(0.0, 255.0) as u16); ((r >> 3) << 11 | (g >> 2) << 5 | b >> 3).to_be_bytes() }).collect()
    }
}
/// Quarts de tour dans le sens horaire.
pub fn rotate(f: &[u8], turns: u8) -> Vec<u8> {
    if turns % 4 == 0 { return f.to_vec(); }
    let mut o = vec![0u8; FRAME];
    let m = SIZE - 1;
    for y in 0..SIZE { for x in 0..SIZE {
        let (nx, ny) = match turns % 4 { 1 => (m - y, x), 2 => (m - x, m - y), _ => (y, m - x) };
        let (a, b) = ((y * SIZE + x) * 2, (ny * SIZE + nx) * 2);
        o[b..b + 2].copy_from_slice(&f[a..a + 2]);
    } }
    o
}


#[cfg(test)]
mod tests {
    use super::*;
    fn px(f: &[u8], x: usize, y: usize) -> u16 { let i = (y * SIZE + x) * 2; u16::from_be_bytes([f[i], f[i + 1]]) }
    #[test]
    fn frame_has_the_exact_size_and_background() {
        let s = Screen { background: [255, 0, 0], ..Default::default() };
        let f = Painter::new().draw(&s, [Some(45.0), Some(60.0)]);
        assert_eq!(f.len(), FRAME);
        assert_eq!(px(&f, 0, 0), 0xF800);
    }
    #[test]
    fn values_change_the_picture_and_missing_ones_do_not_panic() {
        let (p, s) = (Painter::new(), Screen::default());
        assert_ne!(p.draw(&s, [Some(45.0), Some(60.0)]), p.draw(&s, [Some(46.0), Some(60.0)]));
        assert_eq!(p.draw(&s, [None, None]).len(), FRAME);
        assert_eq!(p.draw(&Screen { view: View::Single, ..s }, [Some(120.0), None]).len(), FRAME);
    }
    #[test]
    fn rotation_is_clockwise() {
        let mut f = vec![0u8; FRAME];
        f[0] = 0xAB; // pixel en haut a gauche
        assert_eq!(rotate(&f, 1)[(SIZE - 1) * 2], 0xAB); // un quart de tour : en haut a droite
        assert_eq!(rotate(&f, 2)[FRAME - 2], 0xAB);
        assert_eq!(rotate(&rotate(&f, 3), 1), f);
    }
}
#[cfg(test)] #[test] #[ignore] fn dump() { let s = Screen { colors: [[0x6B, 0, 0xDE], [0xD6, 0, 0xBF]], ..Default::default() }; let p = Painter::new();
    std::fs::write(std::env::var("OUT").unwrap() + "/duo.bin", p.draw(&s, [Some(47.0), Some(38.0)])).unwrap();
    std::fs::write(std::env::var("OUT").unwrap() + "/solo.bin", p.draw(&Screen { view: View::Single, first: Source::Liquid, ..s }, [Some(31.0), None])).unwrap(); }
