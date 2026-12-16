//! Kartezyen düzlem: ekran pikseli ↔ tam sayı `(i32, i32)` dönüşümü ve
//! koordinat sorusunun şıkları.
//!
//! Dönüşüm iki adımdır:
//!
//! 1. [`window_to_virtual`]: pencerenin gerçek pikseli (1920×1080, 4K, ya da
//!    herhangi bir boyut) → 1920×1080'lik sanal düzlem. Görüntü en-boy oranı
//!    korunarak sığdırıldığından kenarlardaki siyah boşluklar hesaba katılır.
//! 2. [`Plane::snap`]: sanal nokta → en yakın tam sayı kesişimi. Düzlemin
//!    yarım birim dışına kadar dokunuş kabul edilir (kenardaki noktalara
//!    parmakla rahat ulaşılsın diye), daha uzağı `None`.
//!
//! Böylece tahta çözünürlüğü ne olursa olsun aynı dokunuş aynı kesişime düşer.

use crate::canvas::{v2, V2};

pub type P = (i32, i32);

/// Pencere pikselini 1920×1080 sanal düzleme çevirir (`present`'in tersi).
pub fn window_to_virtual(px: f64, py: f64, win_w: u32, win_h: u32) -> V2 {
    const VW: f32 = 1920.0;
    const VH: f32 = 1080.0;
    let (w, h) = (win_w.max(1) as f32, win_h.max(1) as f32);
    let k = (w / VW).min(h / VH);
    let (ox, oy) = ((w - VW * k) / 2.0, (h - VH * k) / 2.0);
    v2((px as f32 - ox) / k, (py as f32 - oy) / k)
}

/// Ekrandaki bir koordinat düzlemi: `min..=max` aralığı (iki eksende aynı),
/// `center` mantıksal ortanın ekrandaki yeri, `unit` bir birimin piksel boyu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub center: V2,
    pub unit: f32,
    pub min: i32,
    pub max: i32,
}

impl Plane {
    /// Düzlemi `(x, y, w, h)` alanına kare ızgara olarak sığdırır; kenarlarda
    /// eksen yazıları için yarım birim pay kalır.
    pub fn fit(x: f32, y: f32, w: f32, h: f32, min: i32, max: i32) -> Self {
        let span = (max - min) as f32 + 1.0;
        Self { center: v2(x + w / 2.0, y + h / 2.0), unit: w.min(h) / span, min, max }
    }

    fn mid(&self) -> f32 {
        (self.min + self.max) as f32 / 2.0
    }

    /// Mantıksal nokta → ekran (y yukarı doğru artar).
    pub fn to_screen(&self, (x, y): P) -> V2 {
        self.to_screen_f(x as f32, y as f32)
    }

    pub fn to_screen_f(&self, x: f32, y: f32) -> V2 {
        v2(self.center.x + (x - self.mid()) * self.unit, self.center.y - (y - self.mid()) * self.unit)
    }

    /// Ekran → mantıksal (kesirli).
    pub fn to_logical(&self, pos: V2) -> (f32, f32) {
        ((pos.x - self.center.x) / self.unit + self.mid(), -(pos.y - self.center.y) / self.unit + self.mid())
    }

    /// Dokunulan noktayı en yakın tam sayı kesişimine yuvarlar. Düzlemin
    /// yarım birimden fazla dışındaysa `None`.
    pub fn snap(&self, pos: V2) -> Option<P> {
        let (fx, fy) = self.to_logical(pos);
        let (lo, hi) = (self.min as f32 - 0.5, self.max as f32 + 0.5);
        if fx < lo || fx > hi || fy < lo || fy > hi {
            return None;
        }
        let r = |v: f32| (v.round() as i32).clamp(self.min, self.max);
        Some((r(fx), r(fy)))
    }
}

/// Koordinatı Türkçe yazımla gösterir: `(-3, 4)`.
pub fn fmt_p((x, y): P) -> String {
    format!("({x}, {y})")
}

// ───────────────────────── zorluk ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Kolay,
    Orta,
    Usta,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Kolay, Difficulty::Orta, Difficulty::Usta];

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Kolay => "KOLAY",
            Difficulty::Orta => "ORTA",
            Difficulty::Usta => "USTA",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Difficulty::Kolay => "1. bölge",
            Difficulty::Orta => "4 bölge, negatifler",
            Difficulty::Usta => "4 bölge, zor şıklar",
        }
    }

    pub fn description(self) -> [&'static str; 2] {
        match self {
            Difficulty::Kolay => ["Koordinatlar 0 … 6", "3 gemi · 3 şık"],
            Difficulty::Orta => ["Koordinatlar −5 … 5", "4 gemi · 3 şık"],
            Difficulty::Usta => ["Koordinatlar −5 … 5", "4 gemi · 4 şık (işaret, yer)"],
        }
    }

    /// Düzlemin aralığı.
    pub fn range(self) -> (i32, i32) {
        match self {
            Difficulty::Kolay => (0, 6),
            _ => (-5, 5),
        }
    }

    /// Filodaki gemilerin uzunlukları (nokta sayısı).
    pub fn fleet(self) -> &'static [usize] {
        match self {
            Difficulty::Kolay => &[3, 2, 2],
            _ => &[4, 3, 2, 2],
        }
    }

    /// Koordinat sorusundaki şık sayısı.
    pub fn options(self) -> usize {
        match self {
            Difficulty::Usta => 4,
            _ => 3,
        }
    }

    pub fn contains(self, (x, y): P) -> bool {
        let (lo, hi) = self.range();
        (lo..=hi).contains(&x) && (lo..=hi).contains(&y)
    }
}

// ───────────────────────── koordinat şıkları ─────────────────────────

/// Seçilen yanlış şık için öğretici ipucu: hangi bileşen yanlış?
pub fn miss_hint(chosen: P, want: P) -> &'static str {
    let (sx, sy) = chosen;
    let (wx, wy) = want;
    if (sx, sy) == (wy, wx) {
        "x ile y yer değiştirmiş! Önce x (yatay), sonra y (dikey)."
    } else if sx == wx {
        "x doğru, y yanlış."
    } else if sy == wy {
        "y doğru, x yanlış."
    } else if (sx, sy) == (-wx, -wy) || (sx == -wx && sy != wy) || (sy == -wy && sx != wx) {
        "İşaretlere dikkat: eksi sol ve aşağı!"
    } else {
        "x ve y ikisi de yanlış."
    }
}

/// "Bu noktanın koordinatı?" sorusunun şıkları: doğru cevap ve çeldiriciler,
/// karışık sırada. Çeldiriciler tipik hatalardır: x ile y'nin yer değiştirmesi,
/// işaret hatası, bir birim kayma. Hepsi düzlemin içindedir ve birbirinden farklıdır.
pub fn choices(at: P, d: Difficulty, rng: &mut fastrand::Rng) -> Vec<P> {
    let (x, y) = at;
    let n = d.options();
    let mut tricky: Vec<P> = vec![(y, x), (-x, y), (x, -y), (-x, -y), (-y, -x)];
    let mut near: Vec<P> = vec![(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1), (y + 1, x), (y, x + 1)];
    rng.shuffle(&mut tricky);
    rng.shuffle(&mut near);
    let ok = |p: &P, v: &Vec<P>| *p != at && d.contains(*p) && !v.contains(p);
    let mut out = vec![at];
    // Kolay ve Orta'da bir zor çeldirici + yakın komşular; Usta'da hepsi zor
    let hard = if d == Difficulty::Usta { n - 1 } else { 1 };
    for p in &tricky {
        if out.len() > hard {
            break;
        }
        if ok(p, &out) {
            out.push(*p);
        }
    }
    for p in near.iter().chain(tricky.iter()) {
        if out.len() >= n {
            break;
        }
        if ok(p, &out) {
            out.push(*p);
        }
    }
    rng.shuffle(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane() -> Plane {
        Plane::fit(30.0, 210.0, 900.0, 860.0, -5, 5)
    }

    #[test]
    fn ekran_koordinat_gidis_donus() {
        let pl = plane();
        for x in -5..=5 {
            for y in -5..=5 {
                let s = pl.to_screen((x, y));
                assert_eq!(pl.snap(s), Some((x, y)));
                // birim boyunun %40'ı kadar kayan dokunuş da aynı kesişime düşer
                let d = pl.unit * 0.4;
                assert_eq!(pl.snap(s + v2(d, -d)), Some((x, y)));
            }
        }
        // orijin alanın ortasında, y yukarı artar
        assert_eq!(pl.to_screen((0, 0)), pl.center);
        assert!(pl.to_screen((0, 3)).y < pl.center.y);
        assert!(pl.to_screen((-2, 0)).x < pl.center.x);
    }

    #[test]
    fn duzlem_disi_kabul_edilmez() {
        let pl = plane();
        assert_eq!(pl.snap(pl.to_screen_f(5.4, 0.0)), Some((5, 0)));
        assert_eq!(pl.snap(pl.to_screen_f(5.7, 0.0)), None);
        assert_eq!(pl.snap(pl.to_screen_f(0.0, -5.7)), None);
    }

    #[test]
    fn kolay_duzlem_pozitif() {
        let pl = Plane::fit(30.0, 210.0, 900.0, 860.0, 0, 6);
        assert_eq!(pl.snap(pl.to_screen((0, 0))), Some((0, 0)));
        assert_eq!(pl.snap(pl.to_screen((6, 6))), Some((6, 6)));
        assert_eq!(pl.snap(pl.to_screen_f(-0.7, 2.0)), None);
    }

    #[test]
    fn cozunurlukten_bagimsiz() {
        let pl = plane();
        let target = pl.to_screen((-3, 4));
        // aynı fiziksel orandaki dokunuş 1080p, 4K ve 1280×1024'te aynı kesişim
        for (w, h) in [(1920u32, 1080u32), (3840, 2160), (1280, 1024), (2560, 1440)] {
            let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
            let (ox, oy) = ((w as f32 - 1920.0 * k) / 2.0, (h as f32 - 1080.0 * k) / 2.0);
            let (px, py) = ((target.x * k + ox) as f64, (target.y * k + oy) as f64);
            let v = window_to_virtual(px, py, w, h);
            assert_eq!(pl.snap(v), Some((-3, 4)), "{w}×{h}");
        }
    }

    #[test]
    fn siklar_dogruyu_icerir_ve_farkli() {
        let mut rng = fastrand::Rng::with_seed(5);
        for d in Difficulty::ALL {
            let (lo, hi) = d.range();
            for x in lo..=hi {
                for y in lo..=hi {
                    let c = choices((x, y), d, &mut rng);
                    assert_eq!(c.len(), d.options(), "{d:?} ({x}, {y})");
                    assert_eq!(c.iter().filter(|p| **p == (x, y)).count(), 1);
                    for (i, p) in c.iter().enumerate() {
                        assert!(d.contains(*p));
                        assert!(!c[i + 1..].contains(p));
                    }
                }
            }
        }
        // Usta'da yer değiştirme ya da işaret çeldiricisi mutlaka var
        let c = choices((-3, 4), Difficulty::Usta, &mut rng);
        assert!(c.iter().filter(|p| [(4, -3), (3, 4), (-3, -4), (3, -4), (-4, 3)].contains(p)).count() >= 3);
    }

    #[test]
    fn ipuclari() {
        assert!(miss_hint((4, -3), (-3, 4)).contains("yer değiştirmiş"));
        assert_eq!(miss_hint((2, 1), (2, 5)), "x doğru, y yanlış.");
        assert_eq!(miss_hint((3, 5), (2, 5)), "y doğru, x yanlış.");
        assert!(miss_hint((3, -2), (-3, 2)).contains("İşaret"));
    }
}
