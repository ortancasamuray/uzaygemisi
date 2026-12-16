//! Gizli düşman filosu (Amiral Battı kuralları).
//!
//! Gemiler koordinat düzleminin tam sayı kesişimlerine, yatay ya da dikey
//! ardışık noktalar olarak yerleşir. İki gemi birbirine değmez (çapraz
//! komşuluk dahil); böylece bir isabetten sonra geminin devamı yalnız yatay
//! ya da dikey komşu noktalarda aranır.

use crate::cartesian::{Difficulty, P};

#[derive(Clone, Debug, PartialEq)]
pub struct Ship {
    /// Gemi noktaları, x'e ya da y'ye göre sıralı.
    pub cells: Vec<P>,
    /// Vurulan noktalar.
    pub hit: Vec<P>,
}

impl Ship {
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn sunk(&self) -> bool {
        self.hit.len() == self.cells.len()
    }

    pub fn name(&self) -> &'static str {
        ship_name(self.len())
    }
}

/// Gemi adı uzunluğa göre.
pub fn ship_name(len: usize) -> &'static str {
    match len {
        5.. => "AMİRAL GEMİSİ",
        4 => "ANA GEMİ",
        3 => "KRUVAZÖR",
        _ => "AVCI",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Boşluk: orada gemi yok.
    Empty,
    /// `i`. gemi vuruldu, henüz batmadı.
    Hit(usize),
    /// `i`. gemi battı.
    Sunk(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fleet {
    pub ships: Vec<Ship>,
}

impl Fleet {
    /// Zorluğun filosunu düzleme rastgele yerleştirir.
    pub fn random(d: Difficulty, rng: &mut fastrand::Rng) -> Self {
        let (lo, hi) = d.range();
        'again: loop {
            let mut ships: Vec<Ship> = Vec::new();
            for &len in d.fleet() {
                let mut placed = false;
                for _ in 0..400 {
                    let horizontal = rng.bool();
                    let span = len as i32 - 1;
                    let (x0, y0) = if horizontal {
                        (rng.i32(lo..=hi - span), rng.i32(lo..=hi))
                    } else {
                        (rng.i32(lo..=hi), rng.i32(lo..=hi - span))
                    };
                    let cells: Vec<P> =
                        (0..len as i32).map(|k| if horizontal { (x0 + k, y0) } else { (x0, y0 + k) }).collect();
                    let touches = cells.iter().any(|&(x, y)| {
                        ships.iter().flat_map(|s| &s.cells).any(|&(sx, sy)| (sx - x).abs() <= 1 && (sy - y).abs() <= 1)
                    });
                    if !touches {
                        ships.push(Ship { cells, hit: Vec::new() });
                        placed = true;
                        break;
                    }
                }
                if !placed {
                    continue 'again;
                }
            }
            return Self { ships };
        }
    }

    pub fn ship_at(&self, at: P) -> Option<usize> {
        self.ships.iter().position(|s| s.cells.contains(&at))
    }

    /// `at` noktasına atış. Aynı noktaya ikinci atış (oyun bunu engeller)
    /// geminin durumunu değiştirmez.
    pub fn shoot(&mut self, at: P) -> Outcome {
        let Some(i) = self.ship_at(at) else { return Outcome::Empty };
        let s = &mut self.ships[i];
        if !s.hit.contains(&at) {
            s.hit.push(at);
        }
        if s.sunk() {
            Outcome::Sunk(i)
        } else {
            Outcome::Hit(i)
        }
    }

    pub fn sunk_count(&self) -> usize {
        self.ships.iter().filter(|s| s.sunk()).count()
    }

    pub fn all_sunk(&self) -> bool {
        self.ships.iter().all(Ship::sunk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filo_duzlemde_ve_gemiler_degmez() {
        let mut rng = fastrand::Rng::with_seed(3);
        for d in Difficulty::ALL {
            for _ in 0..300 {
                let f = Fleet::random(d, &mut rng);
                let lens: Vec<usize> = f.ships.iter().map(Ship::len).collect();
                assert_eq!(lens, d.fleet());
                for (i, s) in f.ships.iter().enumerate() {
                    assert!(s.cells.iter().all(|&p| d.contains(p)), "{d:?} {s:?}");
                    // düz çizgi, ardışık noktalar
                    let xs = s.cells.iter().all(|c| c.0 == s.cells[0].0);
                    let ys = s.cells.iter().all(|c| c.1 == s.cells[0].1);
                    assert!(xs || ys);
                    for w in s.cells.windows(2) {
                        assert_eq!((w[1].0 - w[0].0).abs() + (w[1].1 - w[0].1).abs(), 1);
                    }
                    for o in &f.ships[i + 1..] {
                        for a in &s.cells {
                            for b in &o.cells {
                                assert!((a.0 - b.0).abs() > 1 || (a.1 - b.1).abs() > 1, "değiyor: {s:?} {o:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn atis_sonuclari() {
        let mut f = Fleet { ships: vec![Ship { cells: vec![(1, 1), (2, 1)], hit: vec![] }, Ship { cells: vec![(4, 4)], hit: vec![] }] };
        assert_eq!(f.shoot((0, 0)), Outcome::Empty);
        assert_eq!(f.shoot((1, 1)), Outcome::Hit(0));
        assert_eq!(f.shoot((1, 1)), Outcome::Hit(0), "aynı noktaya ikinci atış batırmaz");
        assert_eq!(f.sunk_count(), 0);
        assert_eq!(f.shoot((2, 1)), Outcome::Sunk(0));
        assert!(!f.all_sunk());
        assert_eq!(f.shoot((4, 4)), Outcome::Sunk(1));
        assert!(f.all_sunk());
        assert_eq!(f.sunk_count(), 2);
    }
}
