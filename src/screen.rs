//! Dessin de l'ecran de 240 x 240 pixels, une dalle carree sous une vitre ronde : des elements libres, places par l'utilisateur.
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
    /// Trait horizontal aux bouts arrondis.
    fn pill(&mut self, x0: f32, x1: f32, at: f32, w: f32, c: [f32; 3], a: f32) {
        for y in 0..SIZE as i32 { for x in 0..SIZE as i32 {
            let (px, dy) = (x as f32 + 0.5, y as f32 + 0.5 - at);
            let dist = (px - px.clamp(x0, x1)).hypot(dy);
            self.mix(x, y, c, (w / 2.0 - dist + 0.5).clamp(0.0, 1.0) * a);
        } }
    }
    fn arc(&mut self, at: (f32, f32), from: f32, to: f32, r: f32, w: f32, c: [f32; 3], a: f32) {
        let end = |deg: f32| { let (s, k) = deg.to_radians().sin_cos(); (r * s, -r * k) };
        let (e0, e1) = (end(from), end(to));
        for y in 0..SIZE as i32 { for x in 0..SIZE as i32 {
            let (dx, dy) = (x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1);
            let d = dx.hypot(dy);
            if (d - r).abs() > w { continue; }
            let ang = (dx.atan2(-dy).to_degrees() - from).rem_euclid(360.0);
            let dist = if ang <= to - from { (d - r).abs() } else { (dx - e0.0).hypot(dy - e0.1).min((dx - e1.0).hypot(dy - e1.1)) };
            self.mix(x, y, c, (w / 2.0 - dist + 0.5).clamp(0.0, 1.0) * a);
        } }
    }
}
fn f3(c: Rgb) -> [f32; 3] { c.map(|v| v as f32) }
/// Mesures du moment. Un nombre absent s'affiche « -- ».
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Values { pub cpu: Option<f32>, pub gpu: Option<f32>, pub liquid: Option<f32>, pub pump: Option<f32>, pub fan: Option<f32>, pub clock: String }
impl Values {
    fn get(&self, s: Source) -> Option<f32> { match s { Source::Cpu => self.cpu, Source::Gpu => self.gpu, Source::Liquid => self.liquid, Source::Pump => self.pump, Source::Fan => self.fan, _ => None } }
    fn text(&self, i: &Item) -> String {
        match i.source {
            Source::Text => i.text.clone(),
            Source::Clock => self.clock.clone(),
            Source::Pump | Source::Fan => self.get(i.source).map_or("--".into(), |v| format!("{:.0}", (v / 10.0).round() * 10.0)),
            Source::Line => String::new(),
            s => self.get(s).map_or("--".into(), |v| format!("{v:.0}{}", if i.unit { "°" } else { "" })),
        }
    }
    /// Part de la jauge. L'heure et le texte n'en ont pas : l'anneau est alors plein.
    fn part(&self, s: Source) -> f32 {
        let (lo, hi) = match s { Source::Cpu | Source::Gpu => (30.0, 95.0), Source::Liquid => (20.0, 60.0), Source::Pump => (0.0, 3000.0), Source::Fan => (0.0, 2000.0), _ => return 1.0 };
        self.get(s).map_or(0.0, |v| ((v - lo) / (hi - lo)).clamp(0.02, 1.0))
    }
}
/// Hauteur des chiffres rapportee a la taille de police.
const CAP: f32 = 0.71;

impl Painter {
    pub fn new() -> Self {
        let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or(r"C:\Windows".into())).join("Fonts");
        let font = ["bahnschrift.ttf", "segoeui.ttf", "arial.ttf"].iter().find_map(|f| FontVec::try_from_vec(std::fs::read(dir.join(f)).ok()?).ok());
        Painter { font }
    }
    /// A partir de 100 degres, la taille baisse pour que trois chiffres gardent la place de deux.
    fn px(i: &Item, s: &str) -> f32 { if matches!(i.source, Source::Cpu | Source::Gpu | Source::Liquid) && s.chars().filter(char::is_ascii_digit).count() > 2 { i.size * 0.66 } else { i.size } }
    fn width(&self, s: &str, px: f32) -> f32 { self.font.as_ref().map_or(0.0, |f| { let f = f.as_scaled(px); s.chars().map(|k| f.h_advance(f.glyph_id(k))).sum() }) }
    /// Demi-largeur et demi-hauteur occupees.
    fn half(&self, i: &Item, v: &Values) -> (f32, f32) {
        if i.gauge { return (i.size / 2.0, if i.shape == Shape::Bar { i.thick / 2.0 } else { i.size / 2.0 }); }
        if i.source == Source::Line { return (i.thick / 2.0, i.size / 2.0); }
        let s = v.text(i);
        let px = Self::px(i, &s);
        // L'approche des lettres n'est pas de l'encre : elle est retiree de chaque cote.
        ((self.width(&s, px) / 2.0 - px * 0.045).max(2.0), px * CAP / 2.0)
    }
    /// Rectangle de chaque element (x0, y0, x1, y1), pour la selection a la souris.
    pub fn boxes(&self, s: &Screen, v: &Values) -> Vec<[f32; 4]> { s.items.iter().map(|i| { let (w, h) = self.half(i, v); [i.x - w, i.y - h, i.x + w, i.y + h] }).collect() }
    /// Plus grande taille qui tient dans la dalle sans deplacer l'element, mesuree sur l'encre reelle.
    pub fn fit(&self, i: &Item, v: &Values) -> f32 {
        let side = |c: f32| 2.0 * c.min(240.0 - c);
        if i.source == Source::Line && !i.gauge { return side(i.y).max(8.0); }
        if i.gauge { return side(i.x).min(if i.shape == Shape::Bar { 240.0 } else { side(i.y) }).max(8.0); }
        // Une mesure change sans cesse : la place doit suffire aux 8, larges, et aux 7 et 4, aux coins pointus.
        let t = v.text(i);
        let tries: Vec<String> = if i.source == Source::Text { vec![t] } else {
            ["88", "77", "47", "74"].map(|d| { let mut n = d.chars().cycle(); t.chars().map(|c| if c.is_ascii_digit() || c == '-' { n.next().unwrap() } else { c }).collect() }).into()
        };
        let ok = |size: f32| {
            let mut out = false;
            for t in &tries { self.ink(t, i.x, i.y + size * CAP / 2.0, size, |x, y, a| out |= a > 0.5 && !((0..SIZE as i32).contains(&x) && (0..SIZE as i32).contains(&y))); }
            !out
        };
        let (mut lo, mut hi) = (8.0, 400.0);
        for _ in 0..12 { let m = (lo + hi) / 2.0; if ok(m) { lo = m } else { hi = m } }
        lo
    }
    fn write(&self, c: &mut Canvas, s: &str, cx: f32, base: f32, px: f32, col: [f32; 3]) { self.ink(s, cx, base, px, |x, y, v| c.mix(x, y, col, v)) }
    fn ink(&self, s: &str, cx: f32, base: f32, px: f32, mut f_px: impl FnMut(i32, i32, f32)) {
        let Some(font) = &self.font else { return };
        let f = font.as_scaled(px);
        let mut x = cx - self.width(s, px) / 2.0;
        for k in s.chars() {
            let id = f.glyph_id(k);
            if let Some(o) = font.outline_glyph(id.with_scale_and_position(px, ab_glyph::point(x, base))) {
                let b = o.px_bounds();
                o.draw(|gx, gy, v| f_px(b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, v));
            }
            x += f.h_advance(id);
        }
    }
    /// Image en RGB 5-6-5, octet de poids fort en premier. Les derniers elements passent devant.
    pub fn draw(&self, s: &Screen, v: &Values) -> Vec<u8> {
        let mut c = Canvas(vec![f3(s.background); SIZE * SIZE]);
        let track = if s.background.iter().map(|v| *v as u32).sum::<u32>() > 380 { [0.0; 3] } else { [255.0; 3] };
        for i in &s.items {
            let col = f3(i.color);
            if i.gauge && i.shape == Shape::Bar {
                let w = i.thick.min(i.size);
                let (from, len) = (i.x - i.size / 2.0 + w / 2.0, i.size - w);
                c.pill(from, from + len, i.y, w, track, 0.3);
                let n = v.part(i.source);
                if n > 0.0 { c.pill(from, from + len * n, i.y, w, col, 1.0); }
            } else if i.gauge {
                let w = i.thick.min(i.size / 2.0);
                let r = i.size / 2.0 - w / 2.0;
                let (from, to) = match i.shape { Shape::Full | Shape::Bar => (-180.0, 179.9), Shape::Left => (190.0, 350.0), Shape::Right => (10.0, 170.0) };
                c.arc((i.x, i.y), from, to, r, w, track, 0.14);
                let n = (to - from) * v.part(i.source);
                // Les deux moities se remplissent depuis le bas.
                if n > 0.0 { if i.shape == Shape::Right { c.arc((i.x, i.y), to - n, to, r, w, col, 1.0) } else { c.arc((i.x, i.y), from, from + n, r, w, col, 1.0) } }
            } else if i.source == Source::Line {
                let cover = |p: i32, at: f32, len: f32| ((p as f32 + 1.0).min(at + len / 2.0) - (p as f32).max(at - len / 2.0)).clamp(0.0, 1.0);
                for y in 0..SIZE as i32 { for x in 0..SIZE as i32 { c.mix(x, y, col, cover(x, i.x, i.thick) * cover(y, i.y, i.size)); } }
            } else {
                let t = v.text(i);
                let px = Self::px(i, &t);
                self.write(&mut c, &t, i.x, i.y + px * CAP / 2.0, px, col);
            }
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
    fn vals(cpu: f32) -> Values { Values { cpu: Some(cpu), gpu: Some(38.0), liquid: Some(31.0), pump: Some(2436.0), fan: Some(1232.0), clock: "12:34".into() } }
    /// Points clairs situes a plus de `r` du centre.
    fn lit(f: &[u8], r: f32) -> usize { (0..SIZE * SIZE).filter(|i| px(f, i % SIZE, i / SIZE) == 0xFFFF && ((i % SIZE) as f32 - 119.5).hypot((i / SIZE) as f32 - 119.5) > r).count() }
    #[test]
    fn frame_has_the_exact_size_and_background() {
        let f = Painter::new().draw(&Screen { background: [255, 0, 0], items: vec![], ..Default::default() }, &vals(45.0));
        assert_eq!(f.len(), FRAME);
        assert_eq!(px(&f, 0, 0), 0xF800);
    }
    #[test]
    fn values_change_the_picture_and_missing_ones_do_not_panic() {
        let (p, s) = (Painter::new(), Screen::default());
        assert_ne!(p.draw(&s, &vals(45.0)), p.draw(&s, &vals(46.0)));
        assert_eq!(p.draw(&s, &Values::default()).len(), FRAME);
    }
    #[test]
    fn side_by_side_layout_has_one_gauge_per_half() {
        let p = Painter::new();
        let s = Screen { items: duo(Source::Cpu, Source::Gpu, [[255, 0, 0], [0, 0, 255]], [255; 3]), ..Default::default() };
        assert_eq!(s.items, duo(Source::Cpu, Source::Gpu, [[255, 0, 0], [0, 0, 255]], [255; 3]));
        let count = |f: &[u8], c: u16, r: std::ops::Range<usize>| (0..SIZE).flat_map(|y| r.clone().map(move |x| (x, y))).filter(|(x, y)| px(f, *x, *y) == c).count();
        let (lo, hi) = (p.draw(&s, &vals(40.0)), p.draw(&s, &vals(80.0)));
        assert!(count(&lo, 0xF800, 0..120) > 50 && count(&lo, 0xF800, 120..240) == 0);
        assert!(count(&lo, 0x001F, 120..240) > 50 && count(&lo, 0x001F, 0..120) == 0);
        assert!(count(&hi, 0xF800, 0..120) > count(&lo, 0xF800, 0..120) * 2);
        for t in [30.0, 47.0, 88.0, 100.0] { assert_eq!(lit(&p.draw(&s, &vals(t)), 119.0), 0); }
    }
    /// Encre d'un seul element : (debordement, boite x0 y0 x1 y1).
    fn extent(p: &Painter, i: &Item, v: &Values) -> (bool, [i32; 4]) {
        let (t, mut b, mut out) = (v.text(i), [999, 999, -999, -999], false);
        let px = Painter::px(i, &t);
        p.ink(&t, i.x, i.y + px * CAP / 2.0, px, |x, y, a| if a > 0.5 { b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]; out |= x < 0 || y < 0 || x > 239 || y > 239; });
        (out, b)
    }
    #[test]
    fn layouts_use_the_whole_square_panel_and_nothing_is_cut_or_overlaps() {
        let p = Painter::new();
        let c = [[9; 3]; 2];
        for (name, items, tall) in [("barres", bars(Source::Cpu, Source::Gpu, c, [255; 3]), 88), ("grands", big(Source::Cpu, Source::Gpu, [255; 3]), 110), ("simple", single(Source::Cpu, c[0], [255; 3]), 155)] {
            for t in 5..=110 {
                let v = Values { cpu: Some(t as f32), gpu: Some(t as f32), ..Default::default() };
                let e: Vec<_> = items.iter().filter(|i| !i.gauge).map(|i| extent(&p, i, &v)).collect();
                for (k, (out, b)) in e.iter().enumerate() {
                    assert!(!out, "{name} {t} element {k} coupe {b:?}");
                    for (_, d) in &e[k + 1..] { assert!(b[2] < d[0] || d[2] < b[0] || b[3] < d[1] || d[3] < b[1], "{name} {t} : {b:?} touche {d:?}"); }
                }
                if t == 88 { assert!(e.iter().any(|(_, b)| b[3] - b[1] >= tall), "{name} trop petit {e:?}"); }
            }
        }
    }
    #[test]
    fn fit_reaches_the_edge_of_the_square_panel() {
        let p = Painter::new();
        for y in [60.0, 120.0] {
            let mut i = Item { unit: false, y, ..Default::default() };
            i.size = p.fit(&i, &vals(88.0));
            assert!(!extent(&p, &i, &vals(88.0)).0);
            assert!(extent(&p, &Item { size: i.size * 1.05, ..i }, &vals(88.0)).0);
        }
    }
    #[test]
    fn bar_fills_from_left_to_right() {
        let p = Painter::new();
        let s = Screen { items: vec![Item { gauge: true, shape: Shape::Bar, size: 200.0, thick: 20.0, color: [255, 0, 0], ..Default::default() }], ..Default::default() };
        let red = |t| { let f = p.draw(&s, &vals(t)); (0..SIZE).filter(|x| px(&f, *x, 120) == 0xF800).collect::<Vec<_>>() };
        let (lo, hi) = (red(45.0), red(80.0));
        assert!(lo[0] == hi[0] && hi.len() > lo.len() * 2 && *hi.last().unwrap() < 220);
    }
    #[test]
    fn degree_sign_can_be_hidden() {
        let i = |unit| Item { unit, ..Default::default() };
        assert_eq!((vals(47.0).text(&i(true)), vals(47.0).text(&i(false))), ("47°".into(), "47".into()));
    }
    #[test]
    fn items_can_be_placed_anywhere() {
        let p = Painter::new();
        let s = |x| Screen { items: vec![Item { source: Source::Text, text: "I".into(), x, size: 60.0, ..Default::default() }], ..Default::default() };
        let side = |f: &[u8], r: std::ops::Range<usize>| (0..SIZE).any(|y| r.clone().any(|x| px(f, x, y) == 0xFFFF));
        let (l, r) = (p.draw(&s(60.0), &vals(1.0)), p.draw(&s(180.0), &vals(1.0)));
        assert!(side(&l, 0..120) && !side(&l, 120..240) && side(&r, 120..240) && !side(&r, 0..120));
    }
    #[test]
    fn every_kind_of_item_is_drawn_even_huge_or_off_screen() {
        let p = Painter::new();
        for source in [Source::Cpu, Source::Gpu, Source::Liquid, Source::Pump, Source::Fan, Source::Clock, Source::Text, Source::Line] { for gauge in [false, true] { for (x, size) in [(120.0, 60.0), (0.0, 400.0), (240.0, 8.0)] {
            let s = Screen { items: vec![Item { source, gauge, x, size, text: "Été".into(), ..Default::default() }], ..Default::default() };
            let f = p.draw(&s, &vals(50.0));
            assert_eq!(f.len(), FRAME);
            if x == 120.0 { assert!(f.iter().any(|b| *b != 0), "{source:?}"); }
        } } }
    }
    #[test]
    fn boxes_follow_position_and_size() {
        let s = Screen { items: vec![Item { x: 80.0, y: 90.0, size: 50.0, ..Default::default() }], ..Default::default() };
        let b = Painter::new().boxes(&s, &vals(50.0))[0];
        assert!(((b[0] + b[2]) / 2.0 - 80.0).abs() < 0.1 && ((b[1] + b[3]) / 2.0 - 90.0).abs() < 0.1 && b[3] - b[1] > 30.0);
    }
    #[test]
    fn rotation_is_clockwise() {
        let mut f = vec![0u8; FRAME];
        f[0] = 0xAB; // pixel en haut a gauche
        assert_eq!(rotate(&f, 1)[(SIZE - 1) * 2], 0xAB); // un quart de tour : en haut a droite
        assert_eq!(rotate(&f, 2)[FRAME - 2], 0xAB);
        assert_eq!(rotate(&rotate(&f, 3), 1), f);
    }
    #[test] #[ignore]
    fn dump() {
        let (p, o) = (Painter::new(), std::env::var("OUT").unwrap());
        let c = [[120, 214, 235], [255, 176, 92]]; // memes couleurs que les images du README
        for (n, items) in [("duo", bars(Source::Cpu, Source::Gpu, c, [255; 3])), ("solo", big(Source::Cpu, Source::Gpu, [255; 3])), ("un", single(Source::Cpu, c[0], [255; 3]))] { std::fs::write(format!("{o}/{n}.bin"), p.draw(&Screen { items, ..Default::default() }, &vals(47.0))).unwrap(); }
    }
}
