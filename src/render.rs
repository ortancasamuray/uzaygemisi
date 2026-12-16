//! Ekranlar: menü, bölünmüş radarlar (sol P1 | sağ P2), geri sayım ve maç sonu.
//!
//! Her şey 1920×1080'lik sanal düzlemde çizilir. Her oyuncunun yarısı (960 px):
//!
//! | Bölge | y | İçerik |
//! |---|---|---|
//! | Üst radar paneli (%18) | 0–194 | gemi + puan, **Düşman Filosu kartı**; ortada ortak süre |
//! | Koordinat düzlemi (%82) | 194–1080 | tam sayı ızgarası, X/Y eksenleri, 0 noktası, atış izleri, batan gemiler, nişangah, koordinat sorusu; altta ortada MENÜ |
//!
//! Durağan sahne (zemin, ızgara, panel, kart, atış izleri, batan gemiler)
//! `Canvas::layer` ile önbellekte tutulur; her karede yalnız nişangah, soru
//! kutusu, lazer, patlama, süre ve iletiler çizilir.

use std::f32::consts::TAU;

use crate::canvas::{hex, hexa, mix, v2, Align, Canvas, V2};
use crate::cartesian::{fmt_p, Difficulty, Plane, P};
use crate::fleet::{Outcome, Ship};
use crate::game::{Game, Player, State, COUNTDOWN, LASER, LOCK, OVER_LOCK, P_COLORS, P_NAMES, SHOT_LIFE};

pub const W: f32 = 1920.0;
pub const H: f32 = 1080.0;
pub const HALF_W: f32 = 960.0;
pub const TOP_H: f32 = 194.0;
/// Bir oyuncunun koordinat düzlemi alanının genişliği.
const PLANE_W: f32 = 850.0;
const SPACE: u32 = 0x0F172A;
const GRID: u32 = 0x334155;
const AXIS: u32 = 0xE2E8F0;
const INK: u32 = 0x020617;
const WHITE: u32 = 0xFFFFFF;
const YELLOW: u32 = 0xFACC15;
const GREEN: u32 = 0x7CFF6B;
const RED: u32 = 0xFF5252;

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, p: V2) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
}

pub struct Buttons {
    pub modes: [Rect; 3],
    pub duration: Rect,
    pub mute: Rect,
    pub quit: Rect,
    pub menu: Rect,
    pub again: Rect,
    pub to_menu: Rect,
}

impl Buttons {
    pub const fn get() -> Self {
        Self {
            modes: [Rect::new(180.0, 420.0, 480.0, 300.0), Rect::new(720.0, 420.0, 480.0, 300.0), Rect::new(1260.0, 420.0, 480.0, 300.0)],
            duration: Rect::new(510.0, H - 112.0, 340.0, 84.0),
            mute: Rect::new(880.0, H - 112.0, 280.0, 84.0),
            quit: Rect::new(1190.0, H - 112.0, 240.0, 84.0),
            menu: Rect::new(885.0, 960.0, 150.0, 100.0),
            again: Rect::new(W / 2.0 - 520.0, H - 150.0, 500.0, 120.0),
            to_menu: Rect::new(W / 2.0 + 20.0, H - 150.0, 500.0, 120.0),
        }
    }
}

/// Oyuncunun koordinat düzlemi (moda göre −5…5 ya da 0…6).
pub fn plane(p: usize, d: Difficulty) -> Plane {
    let (min, max) = d.range();
    // düzlemler dış kenarlara yaslanır; ortada altta MENÜ düğmesine yer kalır
    let x = if p == 0 { 20.0 } else { W - 20.0 - PLANE_W };
    Plane::fit(x, TOP_H + 16.0, PLANE_W, H - TOP_H - 26.0, min, max)
}

/// Koordinat sorusu kutusu ve şık düğmeleri. Kutu nişan noktasının üstünde
/// (yer yoksa altında) durur, oyuncunun düzleminin içinde kalır.
pub fn pick_layout(p: usize, d: Difficulty, at: P, n: usize) -> (Rect, Vec<Rect>) {
    const PAD: f32 = 16.0;
    const TITLE: f32 = 46.0;
    const GAP: f32 = 12.0;
    const BH: f32 = 96.0;
    let bw = if n >= 4 { 170.0 } else { 196.0 };
    let w = n as f32 * bw + (n.max(1) - 1) as f32 * GAP + 2.0 * PAD;
    let h = PAD + TITLE + BH + PAD;
    let pl = plane(p, d);
    let lo = pl.to_screen_f(pl.min as f32 - 0.5, pl.min as f32 - 0.5);
    let hi = pl.to_screen_f(pl.max as f32 + 0.5, pl.max as f32 + 0.5);
    let q = pl.to_screen(at);
    let x = (q.x - w / 2.0).clamp(lo.x, hi.x - w);
    let above = q.y - pl.unit * 0.62 - h;
    let y = if above >= TOP_H + 8.0 { above } else { (q.y + pl.unit * 0.62).min(H - h - 6.0) };
    let bx = Rect::new(x, y, w, h);
    let opts = (0..n).map(|i| Rect::new(x + PAD + i as f32 * (bw + GAP), y + PAD + TITLE, bw, BH)).collect();
    (bx, opts)
}

/// Üst panel yerleşimi (2. oyuncuda aynalı): (puan kutusu, düşman filosu kartı).
fn top_rects(p: usize) -> (Rect, Rect) {
    if p == 0 {
        (Rect::new(16.0, 12.0, 236.0, 170.0), Rect::new(264.0, 12.0, 584.0, 170.0))
    } else {
        (Rect::new(1668.0, 12.0, 236.0, 170.0), Rect::new(1072.0, 12.0, 584.0, 170.0))
    }
}

/// Lazerin çıktığı yer: oyuncunun gemisinin burnu.
fn ship_nose(p: usize) -> V2 {
    let (sb, _) = top_rects(p);
    v2(sb.x + 52.0, sb.y + 128.0)
}

/// Yazıyı `max_w` genişliğe sığacak boyuta küçültür.
fn fit(c: &mut Canvas, s: &str, px: f32, max_w: f32) -> f32 {
    px.min(px * max_w / c.text.measure(s, px).max(1.0))
}

// ───────────────────────── ana çizim ─────────────────────────

pub fn draw(c: &mut Canvas, g: &Game) {
    match g.state {
        State::Menu => draw_menu(c, g),
        _ => {
            draw_play(c, g);
            match g.state {
                State::Countdown { t } => draw_countdown(c, t),
                State::MatchOver { t } => draw_over(c, g, t),
                _ => {}
            }
        }
    }
}

fn stars(c: &mut Canvas, n: usize, alpha: f32) {
    for i in 0..n {
        let x = ((i * 211 + 37) % 1913) as f32 + 3.0;
        let y = ((i * 97 + 11) % 1071) as f32 + 4.0;
        let r = if i % 7 == 0 { 2.2 } else { 1.3 };
        c.circle(x, y, r, hexa(WHITE, alpha * if i % 3 == 0 { 0.8 } else { 0.4 }));
    }
}

fn draw_background(c: &mut Canvas, d: Difficulty) {
    let key = format!("zemin-{d:?}");
    c.background(&key, |c| {
        c.clear(hex(SPACE));
        stars(c, 160, 0.6);
        for p in 0..2 {
            let ox = p as f32 * HALF_W;
            let (body, _) = P_COLORS[p];
            c.vgrad(ox, 0.0, HALF_W, TOP_H, 0.0, mix(hex(0x020617), hex(body), 0.3), hex(0x020617));
            c.rect(ox, TOP_H - 5.0, HALF_W, 5.0, hex(body));
            draw_grid(c, &plane(p, d), p);
        }
        c.rect(W / 2.0 - 4.0, 0.0, 8.0, H, hex(0x000000));
    });
}

/// Izgara, eksenler, sayılar, X/Y ve 0 etiketleri.
fn draw_grid(c: &mut Canvas, pl: &Plane, p: usize) {
    let (min, max) = (pl.min, pl.max);
    let u = pl.unit;
    let lo = pl.to_screen_f(min as f32 - 0.5, min as f32 - 0.5);
    let hi = pl.to_screen_f(max as f32 + 0.5, max as f32 + 0.5);
    // radar camı
    c.rrect(lo.x, hi.y, hi.x - lo.x, lo.y - hi.y, 24.0, hexa(0x0B1225, 0.85));
    c.rrect_stroke(lo.x, hi.y, hi.x - lo.x, lo.y - hi.y, 24.0, 3.0, hexa(P_COLORS[p].0, 0.6));
    // bölge numaraları (soluk)
    if min < 0 {
        let k = (max as f32) / 2.0;
        for (x, y, s) in [(k, k, "I"), (-k, k, "II"), (-k, -k, "III"), (k, -k, "IV")] {
            let q = pl.to_screen_f(x, y);
            c.text(s, q.x, q.y, u * 1.3, hexa(0x1E3A5F, 0.55), Align::Center);
        }
    }
    for i in min..=max {
        let a = pl.to_screen_f(i as f32, min as f32);
        let b = pl.to_screen_f(i as f32, max as f32);
        c.line(a.x, a.y, b.x, b.y, 2.0, hex(GRID));
        let a = pl.to_screen_f(min as f32, i as f32);
        let b = pl.to_screen_f(max as f32, i as f32);
        c.line(a.x, a.y, b.x, b.y, 2.0, hex(GRID));
    }
    // eksenler (oklarıyla)
    let ext = 0.42;
    let o = pl.to_screen((0, 0));
    let xl = pl.to_screen_f(min as f32 - if min < 0 { ext } else { 0.0 }, 0.0);
    let xr = pl.to_screen_f(max as f32 + ext, 0.0);
    let yb = pl.to_screen_f(0.0, min as f32 - if min < 0 { ext } else { 0.0 });
    let yt = pl.to_screen_f(0.0, max as f32 + ext);
    c.line(xl.x, o.y, xr.x, o.y, 4.0, hex(AXIS));
    c.line(o.x, yb.y, o.x, yt.y, 4.0, hex(AXIS));
    c.polygon(&[v2(xr.x + 14.0, o.y), v2(xr.x - 6.0, o.y - 10.0), v2(xr.x - 6.0, o.y + 10.0)], hex(AXIS));
    c.polygon(&[v2(o.x, yt.y - 14.0), v2(o.x - 10.0, yt.y + 6.0), v2(o.x + 10.0, yt.y + 6.0)], hex(AXIS));
    c.text_outline("X", xr.x + 6.0, o.y - 30.0, 34.0, hex(WHITE), hex(INK), Align::Center);
    c.text_outline("Y", o.x + 30.0, yt.y - 4.0, 34.0, hex(WHITE), hex(INK), Align::Center);
    // kesişim noktaları ve sayılar
    let px = (u * 0.32).clamp(20.0, 30.0);
    for i in min..=max {
        for j in min..=max {
            let q = pl.to_screen((i, j));
            c.circle(q.x, q.y, 3.0, hex(0x64748B));
        }
        if i == 0 {
            continue;
        }
        let q = pl.to_screen((i, 0));
        c.line(q.x, q.y - 7.0, q.x, q.y + 7.0, 3.0, hex(AXIS));
        c.text_outline(&i.to_string(), q.x, q.y + px * 0.95, px, hex(0xCBD5E1), hex(INK), Align::Center);
        let q = pl.to_screen((0, i));
        c.line(q.x - 7.0, q.y, q.x + 7.0, q.y, 3.0, hex(AXIS));
        c.text_outline(&i.to_string(), q.x - px * 0.55, q.y, px, hex(0xCBD5E1), hex(INK), Align::Right);
    }
    c.text_outline("0", o.x - px * 0.5, o.y + px * 0.8, px, hex(YELLOW), hex(INK), Align::Center);
    c.circle(o.x, o.y, 6.0, hex(YELLOW));
}

/// Gemimiz (burnu aşağıda, radara bakar).
fn draw_ship(c: &mut Canvas, x: f32, y: f32, s: f32, p: usize) {
    let (body, light) = P_COLORS[p];
    c.polygon(&[v2(x, y + s), v2(x - s * 0.9, y - s * 0.2), v2(x - s * 0.35, y - s * 0.45), v2(x + s * 0.35, y - s * 0.45), v2(x + s * 0.9, y - s * 0.2)], hex(body));
    c.polygon(&[v2(x, y + s * 0.75), v2(x - s * 0.3, y - s * 0.35), v2(x + s * 0.3, y - s * 0.35)], hex(light));
    c.circle(x, y + s * 0.05, s * 0.2, hex(0x0EA5E9));
    c.circle(x - s * 0.06, y - s * 0.01, s * 0.07, hexa(WHITE, 0.8));
    c.rect(x - s * 0.3, y - s * 0.62, s * 0.6, s * 0.18, hex(0x475569));
}

/// Düşman uçan dairesi (isabette görünür).
fn draw_saucer(c: &mut Canvas, q: V2, s: f32, a: f32) {
    let pts: Vec<V2> = (0..28).map(|i| {
        let t = i as f32 / 28.0 * TAU;
        v2(q.x + t.cos() * s, q.y + t.sin() * s * 0.36)
    }).collect();
    c.circle(q.x, q.y - s * 0.18, s * 0.45, hexa(0x22D3EE, a));
    c.polygon(&pts, hexa(0x94A3B8, a));
    for k in [-0.6f32, -0.2, 0.2, 0.6] {
        c.circle(q.x + k * s, q.y + s * 0.05, s * 0.08, hexa(0xF43F5E, a));
    }
}

fn scene_key(g: &Game) -> String {
    let mut k = format!("{:?}|{}", g.difficulty, g.state == State::Combat);
    for (p, pl) in g.players.iter().enumerate() {
        k.push_str(&format!("|{p}:{}:{}:{}:{}", pl.score, pl.hits, pl.marks.len(), pl.sunk()));
    }
    k
}

/// "2:05"
fn clock(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn draw_play(c: &mut Canvas, g: &Game) {
    c.layer(&scene_key(g), |c| {
        draw_background(c, g.difficulty);
        for p in 0..2 {
            draw_still(c, g, p);
        }
    });
    for p in 0..2 {
        draw_live(c, g, p);
    }
    // ortak süre
    let left = g.remaining.ceil().max(0.0) as u32;
    let warn = g.state == State::Combat && left <= 10;
    let pulse = if warn { 0.5 + 0.5 * (g.time * 8.0).sin() } else { 0.0 };
    let (x, y, w, h) = (860.0, 12.0, 200.0, 170.0);
    c.rrect(x, y, w, h, 22.0, mix(hex(0x020617), hex(0xB91C1C), pulse * 0.8));
    c.rrect_stroke(x, y, w, h, 22.0, 4.0, hex(if warn { RED } else { YELLOW }));
    c.text_outline(&clock(left), x + w / 2.0, y + 72.0, 70.0, hex(WHITE), hex(INK), Align::Center);
    c.text("kalan süre", x + w / 2.0, y + 138.0, 26.0, hexa(WHITE, 0.8), Align::Center);
    let b = Buttons::get().menu;
    let armed = g.menu_armed > 0.0;
    c.rrect(b.x, b.y, b.w, b.h, 14.0, if armed { hexa(0xDC2626, 0.95) } else { hexa(0x1E293B, 0.95) });
    c.rrect_stroke(b.x, b.y, b.w, b.h, 14.0, 3.0, hexa(WHITE, 0.6));
    c.text(if armed { "EMİN MİSİN?" } else { "MENÜ" }, b.cx(), b.cy(), if armed { 22.0 } else { 30.0 }, hex(WHITE), Align::Center);
    if g.go_flash > 0.0 {
        let a = (g.go_flash / 0.8).min(1.0);
        let s = 1.0 + (1.0 - a) * 0.4;
        c.text_outline("ATEŞ SERBEST!", W / 2.0, H / 2.0, 130.0 * s, hexa(YELLOW, a), hexa(INK, a), Align::Center);
    }
}

/// Batan düşman gemisi: noktalarını kaplayan kapsül gövde.
fn draw_wreck(c: &mut Canvas, pl: &Plane, s: &Ship) {
    let (a, b) = (pl.to_screen(s.cells[0]), pl.to_screen(s.cells[s.len() - 1]));
    let r = pl.unit * 0.36;
    let (x0, y0) = (a.x.min(b.x) - r, a.y.min(b.y) - r);
    let (w, h) = ((a.x - b.x).abs() + 2.0 * r, (a.y - b.y).abs() + 2.0 * r);
    c.rrect(x0, y0, w, h, r, hexa(0x475569, 0.95));
    c.rrect(x0 + 6.0, y0 + 6.0, w - 12.0, h - 12.0, r - 6.0, hexa(0x94A3B8, 0.9));
    c.rrect_stroke(x0, y0, w, h, r, 4.0, hex(RED));
    let m = v2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    c.circle(m.x, m.y, r * 0.45, hex(0x0EA5E9));
}

/// Kalıcı atış izi.
fn draw_mark(c: &mut Canvas, pl: &Plane, at: P, hit: bool) {
    let q = pl.to_screen(at);
    let u = pl.unit;
    if hit {
        c.circle(q.x, q.y, u * 0.3, hex(0xEA580C));
        c.circle(q.x, q.y, u * 0.19, hex(0xFDE047));
        let r = u * 0.2;
        c.line(q.x - r, q.y - r, q.x + r, q.y + r, 5.0, hex(0x7F1D1D));
        c.line(q.x - r, q.y + r, q.x + r, q.y - r, 5.0, hex(0x7F1D1D));
    } else {
        c.ring(q.x, q.y, u * 0.2, 4.0, hexa(0x94A3B8, 0.9));
        c.circle(q.x, q.y, 5.0, hexa(0x94A3B8, 0.9));
    }
}

/// Durağan: puan kutusu + gemi, düşman filosu kartı, atış izleri, batan gemiler.
fn draw_still(c: &mut Canvas, g: &Game, p: usize) {
    let pl = &g.players[p];
    let (body, light) = P_COLORS[p];
    let (sb, cb) = top_rects(p);
    c.rrect(sb.x, sb.y, sb.w, sb.h, 20.0, hexa(INK, 0.8));
    c.rrect_stroke(sb.x, sb.y, sb.w, sb.h, 20.0, 4.0, hex(body));
    draw_ship(c, sb.x + 52.0, sb.y + 92.0, 40.0, p);
    let tx = sb.x + 156.0;
    c.text(P_NAMES[p], tx, sb.y + 26.0, 22.0, hex(light), Align::Center);
    let s = pl.score.to_string();
    let spx = fit(c, &s, 58.0, 124.0);
    c.text_outline(&s, tx, sb.y + 82.0, spx, hex(WHITE), hex(INK), Align::Center);
    c.text(&format!("İSABET {}", pl.hits), tx, sb.y + 140.0, 24.0, hex(GREEN), Align::Center);
    // düşman filosu kartı: her gemi uzunluğu kadar kutucuk, batan kırmızı
    let ships = &pl.fleet.ships;
    c.rrect(cb.x, cb.y, cb.w, cb.h, 22.0, hexa(0x0B1225, 0.95));
    c.rrect_stroke(cb.x, cb.y, cb.w, cb.h, 22.0, 4.0, hex(light));
    c.text(&format!("DÜŞMAN FİLOSU · BATAN {}/{}", pl.sunk(), ships.len()), cb.cx(), cb.y + 28.0, 26.0, hexa(0x7DD3FC, 0.95), Align::Center);
    let (cell, gap) = (40.0, 22.0);
    let total: f32 = ships.iter().map(|s| s.len() as f32 * cell).sum::<f32>() + gap * (ships.len().max(1) - 1) as f32;
    let mut x = cb.cx() - total / 2.0;
    let y = cb.y + 66.0;
    for s in ships {
        let w = s.len() as f32 * cell;
        let sunk = s.sunk();
        for k in 0..s.len() {
            let cx = x + k as f32 * cell;
            c.rrect(cx + 3.0, y, cell - 6.0, cell, 8.0, if sunk { hex(0x7F1D1D) } else { hex(0x334155) });
            c.rrect_stroke(cx + 3.0, y, cell - 6.0, cell, 8.0, 3.0, if sunk { hex(RED) } else { hexa(WHITE, 0.6) });
        }
        if sunk {
            c.line(x + 6.0, y + 4.0, x + w - 6.0, y + cell - 4.0, 5.0, hex(RED));
            c.line(x + 6.0, y + cell - 4.0, x + w - 6.0, y + 4.0, 5.0, hex(RED));
        }
        let name = s.name();
        let npx = fit(c, name, 20.0, w + gap - 4.0);
        c.text(name, x + w / 2.0, y + cell + 26.0, npx, if sunk { hex(RED) } else { hexa(WHITE, 0.85) }, Align::Center);
        x += w + gap;
    }
    // radar: batan gemiler, atış izleri
    let pln = plane(p, g.difficulty);
    for s in ships.iter().filter(|s| s.sunk()) {
        draw_wreck(c, &pln, s);
    }
    for &(at, hit) in &pl.marks {
        draw_mark(c, &pln, at, hit);
    }
}

/// Nişangah: kesişimden geçen yatay/dikey çizgiler ve halka.
fn draw_crosshair(c: &mut Canvas, pln: &Plane, at: P, p: usize) {
    let (body, light) = P_COLORS[p];
    let q = pln.to_screen(at);
    let (a, b) = (pln.to_screen_f(at.0 as f32, pln.min as f32), pln.to_screen_f(at.0 as f32, pln.max as f32));
    c.line(a.x, a.y, b.x, b.y, 4.0, hexa(light, 0.45));
    let (a, b) = (pln.to_screen_f(pln.min as f32, at.1 as f32), pln.to_screen_f(pln.max as f32, at.1 as f32));
    c.line(a.x, a.y, b.x, b.y, 4.0, hexa(light, 0.45));
    let r = pln.unit * 0.36;
    c.ring(q.x, q.y, r, 5.0, hex(body));
    c.ring(q.x, q.y, r, 2.0, hex(WHITE));
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        c.line(q.x + dx * r * 0.55, q.y + dy * r * 0.55, q.x + dx * r * 1.4, q.y + dy * r * 1.4, 5.0, hex(body));
    }
    c.circle(q.x, q.y, 5.0, hex(WHITE));
}

/// Her karede: kilit, nişangah, koordinat sorusu, lazer, patlama, puan, ileti.
fn draw_live(c: &mut Canvas, g: &Game, p: usize) {
    let pl: &Player = &g.players[p];
    let pln = plane(p, g.difficulty);
    let (body, light) = P_COLORS[p];
    let lo = pln.to_screen_f(pln.min as f32 - 0.5, pln.min as f32 - 0.5);
    let hi = pln.to_screen_f(pln.max as f32 + 0.5, pln.max as f32 + 0.5);
    if pl.lock > 0.0 {
        let blink = 0.5 + 0.5 * (g.time * 16.0).sin();
        let a = (0.12 + 0.18 * blink) * (pl.lock / LOCK).min(1.0);
        c.rrect(lo.x, hi.y, hi.x - lo.x, lo.y - hi.y, 24.0, hexa(0xDC2626, a));
        c.rrect_stroke(lo.x, hi.y, hi.x - lo.x, lo.y - hi.y, 24.0, 6.0, hexa(RED, 0.5 + 0.5 * blink));
    }
    // koordinat hatasında doğru nokta ve gerçek koordinatı
    if let (true, Some(f)) = (pl.lock > 0.0, pl.focus) {
        let q = pln.to_screen(f);
        let a = (pl.lock / LOCK).min(1.0);
        c.ring(q.x, q.y, pln.unit * 0.36, 6.0, hexa(YELLOW, a));
        let lbl = fmt_p(f);
        let dy = if f.1 >= pln.max - 1 { pln.unit * 0.8 } else { -pln.unit * 0.8 };
        c.text_outline(&lbl, q.x, q.y + dy, 40.0, hexa(YELLOW, a), hexa(INK, a), Align::Center);
    }
    if let Some(at) = pl.aim.and_then(|a| a.at) {
        draw_crosshair(c, &pln, at, p);
    }
    // koordinat sorusu
    if let Some(pick) = &pl.pick {
        draw_crosshair(c, &pln, pick.at, p);
        let (bx, opts) = pick_layout(p, g.difficulty, pick.at, pick.options.len());
        c.rrect(bx.x, bx.y, bx.w, bx.h, 22.0, hexa(INK, 0.94));
        c.rrect_stroke(bx.x, bx.y, bx.w, bx.h, 22.0, 4.0, hex(light));
        c.text("Bu noktanın koordinatı? Seç ve ateş et!", bx.cx(), bx.y + 38.0, 28.0, hex(WHITE), Align::Center);
        for (r, o) in opts.iter().zip(&pick.options) {
            c.vgrad(r.x, r.y, r.w, r.h, 18.0, hex(body), mix(hex(body), hex(0x000000), 0.4));
            c.rrect_stroke(r.x, r.y, r.w, r.h, 18.0, 3.0, hexa(WHITE, 0.9));
            let s = fmt_p(*o);
            let px = fit(c, &s, 46.0, r.w - 20.0);
            c.text_outline(&s, r.cx(), r.cy(), px, hex(WHITE), hex(INK), Align::Center);
        }
    }
    // lazerler ve sonuçları
    let nose = ship_nose(p);
    for s in &pl.shots {
        let q = pln.to_screen(s.at);
        if s.t < LASER {
            let k = s.t / LASER;
            let tip = nose + (q - nose) * k.min(1.0);
            c.line(nose.x, nose.y, tip.x, tip.y, 12.0, hexa(light, 0.5));
            c.line(nose.x, nose.y, tip.x, tip.y, 4.0, hex(WHITE));
            continue;
        }
        let k = ((s.t - LASER) / (SHOT_LIFE - LASER)).clamp(0.0, 1.0);
        let a = 1.0 - k;
        let lbl = fmt_p(s.at);
        match s.outcome {
            Outcome::Empty => {
                c.ring(q.x, q.y, pln.unit * (0.2 + k * 0.6), 4.0, hexa(0xCBD5E1, a));
                c.text_outline(&lbl, q.x, q.y - pln.unit * 0.8, 32.0, hexa(0xCBD5E1, a), hexa(INK, a), Align::Center);
            }
            Outcome::Hit(_) | Outcome::Sunk(_) => {
                let big = if matches!(s.outcome, Outcome::Sunk(_)) { 1.8 } else { 1.0 };
                c.circle(q.x, q.y, pln.unit * (0.3 + k * 1.2) * big, hexa(0xFDE047, 0.55 * a));
                c.ring(q.x, q.y, pln.unit * (0.4 + k * 1.8) * big, 6.0, hexa(0xFB923C, a));
                for i in 0..10 {
                    let ang = i as f32 / 10.0 * TAU + 0.3;
                    let d = pln.unit * (0.3 + k * 1.6) * big;
                    c.circle(q.x + ang.cos() * d, q.y + ang.sin() * d, 6.0 * a + 1.0, hexa(0xF97316, a));
                }
                c.text_outline(&lbl, q.x, q.y - pln.unit * 0.8, 34.0, hexa(GREEN, a), hexa(INK, a), Align::Center);
            }
        }
    }
    for (s, at, t) in &pl.popups {
        let q = pln.to_screen(*at);
        let a = (1.0 - t / 1.2).clamp(0.0, 1.0);
        c.text_outline(s, q.x, q.y - pln.unit * 1.4 - t * 80.0, 64.0, hexa(YELLOW, a), hexa(INK, a), Align::Center);
    }
    if let Some((main, sub, col, left)) = &pl.msg {
        let a = (left / 0.3).min(1.0);
        let (bw, bh) = (820.0, if sub.is_empty() { 80.0 } else { 120.0 });
        let x = pln.center.x - bw / 2.0;
        // ileti, son nişan alınan noktanın (ve soru kutusunun) karşı yarısında durur
        let low_focus = pl.focus.is_some_and(|f| pln.to_screen(f).y > pln.center.y);
        let top = match &pl.pick {
            Some(pk) => pick_layout(p, g.difficulty, pk.at, pk.options.len()).0.cy() > pln.center.y,
            None => low_focus,
        };
        let y = if top { hi.y + 8.0 } else { lo.y - bh - 8.0 };
        if pl.lock > 0.0 {
            let ly = if top { y + bh + 30.0 } else { y - 30.0 };
            c.text_outline("RADAR KİLİTLİ", pln.center.x, ly, 36.0, hexa(RED, a), hexa(INK, a), Align::Center);
        }
        c.rrect(x, y, bw, bh, 20.0, hexa(INK, 0.85 * a));
        c.rrect_stroke(x, y, bw, bh, 20.0, 4.0, hexa(*col, a));
        let mpx = fit(c, main, 46.0, bw - 40.0);
        c.text_outline(main, pln.center.x, y + 40.0, mpx, hexa(*col, a), hexa(INK, a), Align::Center);
        if !sub.is_empty() {
            let spx = fit(c, sub, 30.0, bw - 40.0);
            c.text(sub, pln.center.x, y + 90.0, spx, hexa(WHITE, a), Align::Center);
        }
    }
}

// ───────────────────────── geri sayım ─────────────────────────

fn draw_countdown(c: &mut Canvas, t: f32) {
    c.rect(0.0, TOP_H, W, H - TOP_H, hexa(0x020617, 0.55));
    let n = (COUNTDOWN - t).ceil().max(1.0) as u32;
    let k = t.fract();
    let s = 1.4 - 0.4 * k.min(1.0);
    c.text_outline(&n.to_string(), W / 2.0, 600.0, 260.0 * s, hexa(YELLOW, 1.0 - k * 0.5), hex(INK), Align::Center);
    c.text_outline("Düşman filosu radarında gizli: nişan al, koordinatı seç, ateş et!", W / 2.0, 800.0, 46.0, hex(WHITE), hex(INK), Align::Center);
}

// ───────────────────────── maç sonu ─────────────────────────

fn draw_over(c: &mut Canvas, g: &Game, t: f32) {
    c.rect(0.0, 0.0, W, H, hexa(0x020617, 0.92 * (t / 0.4).min(1.0)));
    let title = match g.winner() {
        Some(w) => (format!("{} KAZANDI!", P_NAMES[w]), P_COLORS[w].0),
        None => ("BERABERE!".to_string(), 0x64748B),
    };
    let head = if g.finisher.is_some() { "DÜŞMAN FİLOSU YOK EDİLDİ!" } else { "SÜRE BİTTİ!" };
    c.text_outline(head, W / 2.0, 70.0, 56.0, hex(0xFF8C00), hex(INK), Align::Center);
    c.text_outline(&title.0, W / 2.0, 160.0, 104.0, hex(YELLOW), hex(title.1), Align::Center);
    let d = g.difficulty;
    c.text(&format!("Mod: {} ({})  ·  {} dk", d.label(), d.subtitle(), g.duration / 60), W / 2.0, 245.0, 34.0, hexa(WHITE, 0.85), Align::Center);
    for p in 0..2 {
        let pl = &g.players[p];
        let x = if p == 0 { W * 0.26 } else { W * 0.74 };
        let mut y = 330.0;
        c.text_outline(P_NAMES[p], x, y, 52.0, hex(P_COLORS[p].1), hex(INK), Align::Center);
        y += 80.0;
        c.text_outline(&format!("{}/{} gemi batırdı", pl.sunk(), pl.fleet.ships.len()), x, y, 66.0, hex(WHITE), hex(INK), Align::Center);
        y += 78.0;
        for row in [
            format!("Puan: {}  ·  İsabet: {}  ·  Boş: {}", pl.score, pl.hits, pl.empties),
            format!("Koordinat hatası: {}", pl.wrong),
        ] {
            c.text(&row, x, y, 36.0, hex(WHITE), Align::Center);
            y += 48.0;
        }
        y += 14.0;
        let (advice, good) = g.end_message(p);
        c.text_outline(advice, x, y, 34.0, hex(if good { GREEN } else { 0xFF8C00 }), hex(INK), Align::Center);
        if !pl.mistakes.is_empty() {
            y += 46.0;
            c.text("Tekrar çalış:", x, y, 28.0, hexa(WHITE, 0.8), Align::Center);
            y += 38.0;
            for m in pl.mistakes.iter().rev().take(3) {
                let px = fit(c, m, 26.0, 860.0);
                c.text(m, x, y, px, hex(WHITE), Align::Center);
                y += 34.0;
            }
        }
    }
    let enabled = t >= OVER_LOCK;
    let bt = Buttons::get();
    for (rc, text, col) in [(bt.again, "TEKRAR OYNA", 0x22C55E), (bt.to_menu, "ANA MENÜ", 0x64748B)] {
        let a = if enabled { 1.0 } else { 0.4 };
        c.vgrad(rc.x, rc.y, rc.w, rc.h, 30.0, hexa(col, a), mix(hexa(col, a), hexa(0x000000, a), 0.3));
        c.rrect_stroke(rc.x, rc.y, rc.w, rc.h, 30.0, 5.0, hexa(WHITE, a));
        c.text_outline(text, rc.cx(), rc.cy(), 54.0, hexa(WHITE, a), hexa(0x101010, a), Align::Center);
    }
}

// ───────────────────────── menü ─────────────────────────

fn draw_menu(c: &mut Canvas, g: &Game) {
    c.background("menu", draw_menu_static);
    let b = Buttons::get();
    let rows = [
        (b.duration, format!("SÜRE: {} dk", g.duration / 60), 0x1E3A5F),
        (b.mute, (if g.sound_on { "SES: AÇIK" } else { "SES: KAPALI" }).to_string(), if g.sound_on { 0x1C5A3E } else { 0x2A3140 }),
        (b.quit, "ÇIKIŞ".to_string(), 0xB91C1C),
    ];
    for (r, text, col) in rows {
        c.rrect(r.x, r.y, r.w, r.h, 20.0, hex(col));
        c.rrect_stroke(r.x, r.y, r.w, r.h, 20.0, 3.0, hexa(WHITE, 0.7));
        c.text(&text, r.cx(), r.cy(), 32.0, hex(WHITE), Align::Center);
    }
}

fn draw_menu_static(c: &mut Canvas) {
    c.clear(hex(SPACE));
    stars(c, 220, 0.8);
    // süs: solda küçük radar ve hedef, sağda iki gemi
    let mini = Plane::fit(40.0, 60.0, 300.0, 300.0, -3, 3);
    draw_grid(c, &mini, 0);
    let q = mini.to_screen((2, -1));
    draw_saucer(c, q, 30.0, 1.0);
    draw_ship(c, W - 240.0, 170.0, 60.0, 0);
    draw_ship(c, W - 110.0, 230.0, 60.0, 1);
    c.text_outline("UZAY GEMİSİ", W / 2.0, 100.0, 112.0, hex(WHITE), hex(0x0077FF), Align::Center);
    c.text_outline("Koordinat Savaşı", W / 2.0, 190.0, 56.0, hex(0xFFB74D), hex(INK), Align::Center);
    c.text("Düşman filosu radarında gizli: nişan al, koordinatı seç, ateş et!", W / 2.0, 270.0, 36.0, hex(0x7DD3FC), Align::Center);
    c.text_outline("(x, y): önce x (yatay), sonra y (dikey)", W / 2.0, 340.0, 46.0, hex(YELLOW), hex(INK), Align::Center);
    let b = Buttons::get();
    let colors = [0x16A34A, 0x0284C7, 0x9333EA];
    for (i, d) in Difficulty::ALL.iter().enumerate() {
        let r = b.modes[i];
        let col = colors[i];
        c.vgrad(r.x, r.y, r.w, r.h, 30.0, hex(col), mix(hex(col), hex(0x000000), 0.45));
        c.rrect_stroke(r.x, r.y, r.w, r.h, 30.0, 5.0, hexa(WHITE, 0.9));
        c.text_outline(d.label(), r.cx(), r.y + 64.0, 70.0, hex(WHITE), hex(INK), Align::Center);
        c.text(d.subtitle(), r.cx(), r.y + 136.0, 34.0, hex(WHITE), Align::Center);
        let [d1, d2] = d.description();
        c.text(d1, r.cx(), r.y + 198.0, 30.0, hexa(WHITE, 0.9), Align::Center);
        c.text(d2, r.cx(), r.y + 244.0, 30.0, hexa(WHITE, 0.9), Align::Center);
    }
    let rows = [
        "Sol yarı 1. oyuncu (mavi), sağ yarı 2. oyuncu (turuncu); ikiniz aynı anda oynarsınız.",
        "Parmağını kesişime koy, kaydırarak düzelt, kaldır; çıkan şıklardan doğru koordinatı seç.",
        "İsabet olunca geminin devamını yatay ya da dikey komşu noktalarda ara (gemiler birbirine değmez).",
        "Yanlış koordinat seçersen radar 1 sn kilitlenir. Düşman filosunu ilk batıran kazanır.",
    ];
    for (i, r) in rows.iter().enumerate() {
        let px = fit(c, r, 28.0, W - 80.0);
        c.text(r, W / 2.0, 772.0 + i as f32 * 42.0, px, hexa(WHITE, 0.9), Align::Center);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duzlem_yarida_ve_panel_altinda() {
        for d in Difficulty::ALL {
            for p in 0..2 {
                let pl = plane(p, d);
                let ox = p as f32 * HALF_W;
                let lo = pl.to_screen_f(pl.min as f32 - 0.5, pl.min as f32 - 0.5);
                let hi = pl.to_screen_f(pl.max as f32 + 0.5, pl.max as f32 + 0.5);
                assert!(lo.x >= ox && hi.x <= ox + HALF_W, "{d:?} {p}");
                assert!(hi.y >= TOP_H && lo.y <= H);
                // parmakla rahat dokunulacak aralık
                assert!(pl.unit >= 70.0, "{d:?}: {}", pl.unit);
            }
        }
    }

    #[test]
    fn menu_altta_ortada_ve_duzlemlerle_cakismaz() {
        let m = Buttons::get().menu;
        assert!(m.y > H / 2.0 && m.y + m.h <= H);
        assert!(m.x < W / 2.0 && m.x + m.w > W / 2.0);
        for d in Difficulty::ALL {
            for p in 0..2 {
                let pl = plane(p, d);
                let lo = pl.to_screen_f(pl.min as f32 - 0.5, pl.min as f32 - 0.5);
                let hi = pl.to_screen_f(pl.max as f32 + 0.5, pl.max as f32 + 0.5);
                assert!(hi.x + 8.0 <= m.x || lo.x >= m.x + m.w + 8.0, "{d:?} {p}");
            }
        }
    }

    #[test]
    fn soru_kutusu_oyuncunun_duzleminde() {
        for d in Difficulty::ALL {
            let (lo, hi) = d.range();
            for p in 0..2 {
                let pl = plane(p, d);
                let a = pl.to_screen_f(pl.min as f32 - 0.5, pl.min as f32 - 0.5);
                let b = pl.to_screen_f(pl.max as f32 + 0.5, pl.max as f32 + 0.5);
                for x in lo..=hi {
                    for y in lo..=hi {
                        let (bx, opts) = pick_layout(p, d, (x, y), d.options());
                        assert!(bx.x >= a.x - 0.5 && bx.x + bx.w <= b.x + 0.5, "{d:?} {p} ({x},{y})");
                        assert!(bx.y >= TOP_H && bx.y + bx.h <= H, "{d:?} {p} ({x},{y})");
                        // nişan noktasını örtmez
                        let q = pl.to_screen((x, y));
                        assert!(!bx.contains(q), "{d:?} {p} ({x},{y})");
                        for r in &opts {
                            assert!(r.w >= 160.0 && r.h >= 90.0);
                            assert!(r.x >= bx.x && r.x + r.w <= bx.x + bx.w + 0.5);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn panel_bolgeleri_cakismaz() {
        let menu = Buttons::get().menu;
        for p in 0..2 {
            let (sb, cb) = top_rects(p);
            let ox = p as f32 * HALF_W;
            for r in [sb, cb] {
                assert!(r.x >= ox && r.x + r.w <= ox + HALF_W && r.y + r.h <= TOP_H);
                assert!(r.x + r.w <= 860.0 || r.x >= 1060.0, "süre kutusuyla çakışır");
                assert!(r.x + r.w <= menu.x || r.x >= menu.x + menu.w);
            }
        }
    }
}
