//! Oyun durumu ve kuralları (Amiral Battı, koordinat düzleminde).
//!
//! ```text
//!  Menu ──mod seç──► Countdown (3-2-1, 3 sn) ──► Combat (3/5 dk) ──► MatchOver ── TEKRAR OYNA / ANA MENÜ
//!   ▲                                              │ MENÜ (iki dokunuş) / Esc
//!   └──────────────────────────────────────────────┘
//! ```
//!
//! Her oyuncunun radarında **rakibin gizli filosu** vardır (iki filo ayrı
//! rastgele yerleşir; tahta ortak olduğu için kimse kendi gemisini yerleştirmez).
//! İki oyuncu sıra beklemeden, aynı anda ateş eder.
//!
//! **Nişan, koordinat, ateş:** parmak radara inince nişangah en yakın tam sayı
//! kesişimine kilitlenir, sürükledikçe kesişimden kesişime atlar. Parmak
//! kalkınca o noktanın koordinatı sorulur (3 ya da 4 şık). Doğru şık lazeri
//! ateşler: **boş**, **isabet** ya da **battı**. Yanlış şık atış yaptırmaz,
//! doğrusunu ve ipucunu gösterir, radarı 1 sn kilitler.
//!
//! **Kazanma:** rakip filosunu ilk batıran hemen kazanır. Süre biterse en çok
//! gemi batıran, o da eşitse en çok isabet ettiren kazanır.

use crate::cartesian::{choices, fmt_p, miss_hint, Difficulty, P};
use crate::fleet::{Fleet, Outcome};
use crate::input::TouchEvent;
use crate::render::{pick_layout, plane, Buttons};
use crate::sound::{praise, Cue, Sfx};

pub const COUNTDOWN: f32 = 3.0;
pub const LOCK: f32 = 1.0;
pub const OVER_LOCK: f32 = 1.5;
pub const HIT_POINTS: u32 = 100;
pub const SINK_BONUS: u32 = 200;
/// Lazerin hedefe varma süresi (yalnız görünüş; sonuç anında hesaplanır).
pub const LASER: f32 = 0.18;
/// Atış canlandırmasının ekranda kalma süresi.
pub const SHOT_LIFE: f32 = 1.4;
/// Maç süresi seçenekleri (sn).
pub const DURATIONS: [u32; 2] = [180, 300];

pub const P_COLORS: [(u32, u32); 2] = [(0x0077FF, 0x60A5FA), (0xFF5722, 0xFFB74D)];
pub const P_NAMES: [&str; 2] = ["1. OYUNCU", "2. OYUNCU"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Menu,
    Countdown { t: f32 },
    Combat,
    MatchOver { t: f32 },
}

/// Parmağın tuttuğu nişan: `at` o an kilitlendiği kesişim (radar dışında `None`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub id: u64,
    pub at: Option<P>,
}

/// Nişan alınmış, koordinatı sorulan nokta.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub at: P,
    pub options: Vec<P>,
}

/// Ateşlenmiş bir lazer (canlandırma için).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub at: P,
    pub outcome: Outcome,
    pub t: f32,
}

#[derive(Clone, Debug)]
pub struct Player {
    /// Bu oyuncunun avladığı (radarında gizli) rakip filosu.
    pub fleet: Fleet,
    /// Kalıcı atış izleri: (nokta, isabet mi).
    pub marks: Vec<(P, bool)>,
    pub score: u32,
    pub hits: u32,
    pub empties: u32,
    /// Yanlış seçilen koordinat şıkları.
    pub wrong: u32,
    /// Koordinat hatası cezası (sn).
    pub lock: f32,
    pub aim: Option<Aim>,
    pub pick: Option<Pick>,
    /// Son nişan alınan nokta (ileti kutusu onu örtmesin diye).
    pub focus: Option<P>,
    pub shots: Vec<Shot>,
    /// Ekrandaki ileti: (ana satır, alt satır, renk, kalan sn).
    pub msg: Option<(String, String, u32, f32)>,
    /// Uçan puan yazıları: (yazı, nokta, geçen sn).
    pub popups: Vec<(String, P, f32)>,
    /// Koordinat hataları: "nokta → seçilen".
    pub mistakes: Vec<String>,
}

impl Player {
    fn new(fleet: Fleet) -> Self {
        Self {
            fleet,
            marks: Vec::new(),
            score: 0,
            hits: 0,
            empties: 0,
            wrong: 0,
            lock: 0.0,
            aim: None,
            pick: None,
            focus: None,
            shots: Vec::new(),
            msg: None,
            popups: Vec::new(),
            mistakes: Vec::new(),
        }
    }

    pub fn sunk(&self) -> usize {
        self.fleet.sunk_count()
    }

    pub fn shot_at(&self, at: P) -> bool {
        self.marks.iter().any(|(p, _)| *p == at)
    }
}

pub struct Game {
    pub state: State,
    pub difficulty: Difficulty,
    /// Maç süresi (sn).
    pub duration: u32,
    pub remaining: f32,
    pub players: [Player; 2],
    /// Filosunu ilk yok eden (süre dolmadan bittiyse).
    pub finisher: Option<usize>,
    pub time: f32,
    pub go_flash: f32,
    pub menu_armed: f32,
    pub quit: bool,
    pub cues: Vec<Cue>,
    pub sound_on: bool,
    rng: fastrand::Rng,
    praise_n: u32,
    last_tick: i32,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut rng = fastrand::Rng::with_seed(seed);
        let d = Difficulty::Kolay;
        let players = [Player::new(Fleet::random(d, &mut rng)), Player::new(Fleet::random(d, &mut rng))];
        Self {
            state: State::Menu,
            difficulty: d,
            duration: DURATIONS[0],
            remaining: DURATIONS[0] as f32,
            players,
            finisher: None,
            time: 0.0,
            go_flash: 0.0,
            menu_armed: 0.0,
            quit: false,
            cues: Vec::new(),
            sound_on: true,
            rng,
            praise_n: 0,
            last_tick: -1,
        }
    }

    fn sfx(&mut self, s: Sfx) {
        self.cues.push(Cue::Sfx(s));
    }

    fn say(&mut self, text: &'static str) {
        self.cues.push(Cue::Say(text));
    }

    pub fn menu_signature(&self) -> (bool, u32) {
        (self.sound_on, self.duration)
    }

    // ───────────────────────── geçişler ─────────────────────────

    pub fn start_match(&mut self, d: Difficulty) {
        self.difficulty = d;
        let f0 = Fleet::random(d, &mut self.rng);
        let f1 = Fleet::random(d, &mut self.rng);
        self.players = [Player::new(f0), Player::new(f1)];
        self.finisher = None;
        self.remaining = self.duration as f32;
        self.menu_armed = 0.0;
        self.go_flash = 0.0;
        self.last_tick = -1;
        self.state = State::Countdown { t: 0.0 };
        self.sfx(Sfx::Beep);
        self.say("Üç");
    }

    pub fn go_menu(&mut self) {
        for pl in &mut self.players {
            pl.aim = None;
            pl.pick = None;
        }
        self.menu_armed = 0.0;
        self.state = State::Menu;
    }

    pub fn escape(&mut self) -> bool {
        if self.state == State::Menu {
            self.quit = true;
            true
        } else {
            self.go_menu();
            false
        }
    }

    pub fn toggle_duration(&mut self) {
        self.duration = if self.duration == DURATIONS[0] { DURATIONS[1] } else { DURATIONS[0] };
    }

    fn match_over(&mut self, finisher: Option<usize>) {
        for pl in &mut self.players {
            pl.aim = None;
            pl.pick = None;
            pl.lock = 0.0;
        }
        self.finisher = finisher;
        self.state = State::MatchOver { t: 0.0 };
        self.sfx(Sfx::Gong);
        self.say(if finisher.is_some() { "Filo yok edildi!" } else { "Süre bitti!" });
    }

    /// Filoyu ilk yok eden; yoksa en çok gemi batıran, o da eşitse en çok
    /// isabet ettiren kazanır (yine eşitse `None`: berabere).
    pub fn winner(&self) -> Option<usize> {
        if self.finisher.is_some() {
            return self.finisher;
        }
        let key = |p: &Player| (p.sunk(), p.hits);
        match key(&self.players[0]).cmp(&key(&self.players[1])) {
            std::cmp::Ordering::Greater => Some(0),
            std::cmp::Ordering::Less => Some(1),
            std::cmp::Ordering::Equal => None,
        }
    }

    /// Maç sonu öğüdü: (söz, iyi mi). Kaybeden "daha hızlı", koordinatı
    /// yanlış seçen "daha dikkatli" olmalıdır.
    pub fn end_message(&self, p: usize) -> (&'static str, bool) {
        let pl = &self.players[p];
        if pl.hits + pl.empties + pl.wrong == 0 {
            return ("Hiç atış yapmadın!", false);
        }
        let lost = self.winner().is_some_and(|w| w != p);
        match (lost, pl.wrong > 0) {
            (false, false) => ("Hiç koordinat hatası yok!", true),
            (false, true) => ("Koordinatlara daha dikkatli bak!", false),
            (true, false) => ("Hiç hata yok, daha hızlı olmalısın!", false),
            (true, true) => ("Daha hızlı ve daha dikkatli olmalısın!", false),
        }
    }

    // ───────────────────────── atış ─────────────────────────

    fn can_act(&self, p: usize) -> bool {
        self.state == State::Combat && self.players[p].lock <= 0.0
    }

    /// Nişan alınan noktanın koordinatını sorar.
    pub fn ask(&mut self, p: usize, at: P) {
        if !self.can_act(p) {
            return;
        }
        self.players[p].focus = Some(at);
        if self.players[p].shot_at(at) {
            self.players[p].msg = Some((format!("{} noktasına zaten ateş ettin", fmt_p(at)), "Başka bir noktaya nişan al.".into(), 0x94A3B8, 1.4));
            self.sfx(Sfx::Tap);
            return;
        }
        let options = choices(at, self.difficulty, &mut self.rng);
        self.players[p].pick = Some(Pick { at, options });
        self.sfx(Sfx::Tap);
    }

    /// Koordinat şıkkı seçildi: doğruysa ateş, yanlışsa kilit ve ipucu.
    pub fn choose(&mut self, p: usize, i: usize) {
        if !self.can_act(p) {
            return;
        }
        let Some(pick) = self.players[p].pick.take() else { return };
        let Some(&chosen) = pick.options.get(i) else { return };
        if chosen == pick.at {
            self.fire(p, pick.at);
            return;
        }
        let pl = &mut self.players[p];
        pl.wrong += 1;
        pl.lock = LOCK;
        pl.aim = None;
        pl.mistakes.push(format!("{} noktası → {} seçildi", fmt_p(pick.at), fmt_p(chosen)));
        pl.msg = Some((
            format!("Hatalı koordinat! Bu nokta {}", fmt_p(pick.at)),
            miss_hint(chosen, pick.at).to_string(),
            0xFF5252,
            LOCK + 1.2,
        ));
        self.sfx(Sfx::Wrong);
        self.say("Hatalı koordinat!");
    }

    /// `at` noktasına lazer ateşler (koordinat doğru seçildikten sonra).
    pub fn fire(&mut self, p: usize, at: P) {
        if !self.can_act(p) || self.players[p].shot_at(at) {
            return;
        }
        self.sfx(Sfx::Laser);
        let pl = &mut self.players[p];
        let outcome = pl.fleet.shoot(at);
        pl.shots.push(Shot { at, outcome, t: 0.0 });
        pl.marks.push((at, outcome != Outcome::Empty));
        match outcome {
            Outcome::Empty => {
                pl.empties += 1;
                pl.msg = Some((format!("{} boş", fmt_p(at)), "Burada gemi yok.".into(), 0x94A3B8, 1.0));
                self.sfx(Sfx::Empty);
            }
            Outcome::Hit(_) => {
                pl.hits += 1;
                pl.score += HIT_POINTS;
                pl.popups.push((format!("+{HIT_POINTS}"), at, 0.0));
                let (_, shown) = praise(self.praise_n);
                pl.msg = Some((
                    format!("{shown}  {} İSABET", fmt_p(at)),
                    "Geminin devamı yatay ya da dikey komşu noktada!".into(),
                    0x7CFF6B,
                    1.4,
                ));
                self.sfx(Sfx::Boom);
                // övgü her üç isabette bir: anons kuyruğu dolmasın
                if self.praise_n % 3 == 0 {
                    self.say(praise(self.praise_n).0);
                }
                self.praise_n += 1;
            }
            Outcome::Sunk(i) => {
                pl.hits += 1;
                pl.score += HIT_POINTS + SINK_BONUS;
                pl.popups.push((format!("+{}", HIT_POINTS + SINK_BONUS), at, 0.0));
                let name = pl.fleet.ships[i].name();
                let left = pl.fleet.ships.len() - pl.sunk();
                let sub = if left == 0 { "Düşman filosu yok edildi!".to_string() } else { format!("{left} gemi kaldı") };
                pl.msg = Some((format!("{name} BATTI!"), sub, 0xFACC15, 1.8));
                let all = pl.fleet.all_sunk();
                self.sfx(Sfx::Boom);
                self.sfx(Sfx::Sink);
                if all {
                    self.match_over(Some(p));
                } else {
                    self.say("Gemi batırıldı!");
                }
            }
        }
    }

    // ───────────────────────── dokunma ─────────────────────────

    fn snap(&self, p: usize, pos: crate::canvas::V2) -> Option<P> {
        plane(p, self.difficulty).snap(pos)
    }

    pub fn touch(&mut self, ev: TouchEvent) {
        let b = Buttons::get();
        match ev {
            TouchEvent::Down { id, player, pos } => match self.state {
                State::Menu => {
                    for (i, r) in b.modes.iter().enumerate() {
                        if r.contains(pos) {
                            self.start_match(Difficulty::ALL[i]);
                            return;
                        }
                    }
                    if b.duration.contains(pos) {
                        self.toggle_duration();
                        self.sfx(Sfx::Tap);
                    } else if b.mute.contains(pos) {
                        self.sound_on = !self.sound_on;
                        self.sfx(Sfx::Tap);
                    } else if b.quit.contains(pos) {
                        self.quit = true;
                    }
                }
                State::MatchOver { t } => {
                    if t >= OVER_LOCK {
                        if b.again.contains(pos) {
                            self.start_match(self.difficulty);
                        } else if b.to_menu.contains(pos) {
                            self.go_menu();
                        }
                    }
                }
                State::Countdown { .. } | State::Combat => {
                    if b.menu.contains(pos) {
                        if self.menu_armed > 0.0 {
                            self.go_menu();
                        } else {
                            self.menu_armed = 2.5;
                            self.sfx(Sfx::Tap);
                        }
                        return;
                    }
                    if !self.can_act(player) || self.players[player].aim.is_some() {
                        return;
                    }
                    // açık soru: şıkka dokunuş seçer, kutunun kendisi yutar
                    if let Some(pick) = &self.players[player].pick {
                        let (bx, opts) = pick_layout(player, self.difficulty, pick.at, pick.options.len());
                        if let Some(i) = opts.iter().position(|r| r.contains(pos)) {
                            self.choose(player, i);
                            return;
                        }
                        if bx.contains(pos) {
                            return;
                        }
                    }
                    if let Some(at) = self.snap(player, pos) {
                        let pl = &mut self.players[player];
                        pl.pick = None;
                        pl.aim = Some(Aim { id, at: Some(at) });
                        self.sfx(Sfx::Tick);
                    }
                }
            },
            TouchEvent::Move { id, pos } => {
                for p in 0..2 {
                    let at = self.snap(p, pos);
                    if let Some(aim) = &mut self.players[p].aim {
                        if aim.id == id && aim.at != at {
                            aim.at = at;
                            if at.is_some() {
                                self.cues.push(Cue::Sfx(Sfx::Tick));
                            }
                        }
                    }
                }
            }
            TouchEvent::Up { id } => {
                for p in 0..2 {
                    if let Some(aim) = self.players[p].aim {
                        if aim.id == id {
                            self.players[p].aim = None;
                            if let Some(at) = aim.at {
                                self.ask(p, at);
                            }
                        }
                    }
                }
            }
        }
    }

    // ───────────────────────── zaman ─────────────────────────

    pub fn update(&mut self, dt: f32) {
        let dt = dt.min(0.1);
        self.time += dt;
        self.menu_armed = (self.menu_armed - dt).max(0.0);
        self.go_flash = (self.go_flash - dt).max(0.0);
        for pl in &mut self.players {
            pl.lock = (pl.lock - dt).max(0.0);
            if let Some((_, _, _, left)) = &mut pl.msg {
                *left -= dt;
                if *left <= 0.0 {
                    pl.msg = None;
                }
            }
            for s in &mut pl.shots {
                s.t += dt;
            }
            pl.shots.retain(|s| s.t < SHOT_LIFE);
            for (_, _, t) in &mut pl.popups {
                *t += dt;
            }
            pl.popups.retain(|(_, _, t)| *t < 1.2);
        }
        match self.state {
            State::Menu => {}
            State::Countdown { t } => {
                let nt = t + dt;
                if nt >= COUNTDOWN {
                    self.state = State::Combat;
                    self.go_flash = 0.8;
                    self.sfx(Sfx::Fanfare);
                    self.say("Başla!");
                } else {
                    if nt.floor() > t.floor() {
                        self.sfx(Sfx::Beep);
                        self.say(if nt.floor() as i32 == 1 { "İki" } else { "Bir" });
                    }
                    self.state = State::Countdown { t: nt };
                }
            }
            State::Combat => {
                self.remaining -= dt;
                let left = self.remaining.ceil() as i32;
                if (1..=5).contains(&left) && left != self.last_tick {
                    self.last_tick = left;
                    self.sfx(Sfx::Beep);
                }
                if self.remaining <= 0.0 {
                    self.remaining = 0.0;
                    self.match_over(None);
                }
            }
            State::MatchOver { t } => {
                let nt = t + dt;
                if t < 1.6 && nt >= 1.6 {
                    match self.winner() {
                        Some(0) => self.say("Birinci oyuncu kazandı!"),
                        Some(_) => self.say("İkinci oyuncu kazandı!"),
                        None => self.say("Berabere!"),
                    }
                    self.sfx(Sfx::Fanfare);
                }
                self.state = State::MatchOver { t: nt };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::Ship;

    fn combat(d: Difficulty) -> Game {
        let mut g = Game::new(42);
        g.start_match(d);
        for _ in 0..40 {
            g.update(0.1);
        }
        assert_eq!(g.state, State::Combat);
        g
    }

    /// Bilinen filo: iki gemi.
    fn known(g: &mut Game, p: usize) {
        g.players[p].fleet = Fleet {
            ships: vec![
                Ship { cells: vec![(1, 1), (2, 1), (3, 1)], hit: vec![] },
                Ship { cells: vec![(-2, 3), (-2, 4)], hit: vec![] },
            ],
        };
    }

    fn tap(g: &mut Game, p: usize, id: u64, at: P) {
        let pos = plane(p, g.difficulty).to_screen(at);
        g.touch(TouchEvent::Down { id, player: p, pos });
        g.touch(TouchEvent::Up { id });
    }

    /// Açık sorudaki şıkka dokunur.
    fn pick(g: &mut Game, p: usize, id: u64, want: P) {
        let pk = g.players[p].pick.clone().expect("soru açık değil");
        let (_, opts) = pick_layout(p, g.difficulty, pk.at, pk.options.len());
        let i = pk.options.iter().position(|o| *o == want).expect("şık yok");
        g.touch(TouchEvent::Down { id, player: p, pos: v2c(opts[i].cx(), opts[i].cy()) });
        g.touch(TouchEvent::Up { id });
    }

    fn v2c(x: f32, y: f32) -> crate::canvas::V2 {
        crate::canvas::v2(x, y)
    }

    /// Nişan al ve doğru koordinatı seç.
    fn shoot(g: &mut Game, p: usize, at: P) {
        tap(g, p, 100, at);
        pick(g, p, 101, at);
    }

    #[test]
    fn durum_makinesi() {
        let mut g = Game::new(1);
        assert_eq!(g.state, State::Menu);
        g.start_match(Difficulty::Kolay);
        assert!(matches!(g.state, State::Countdown { .. }));
        for _ in 0..40 {
            g.update(0.1);
        }
        assert_eq!(g.state, State::Combat);
        assert!(g.cues.contains(&Cue::Say("Başla!")));
        for _ in 0..(DURATIONS[0] as usize * 10 + 10) {
            g.update(0.1);
        }
        assert!(matches!(g.state, State::MatchOver { .. }));
        assert!(g.cues.contains(&Cue::Say("Süre bitti!")));
        for _ in 0..20 {
            g.update(0.1);
        }
        assert!(g.cues.contains(&Cue::Say("Berabere!")));
    }

    #[test]
    fn iki_filo_farkli() {
        let g = combat(Difficulty::Orta);
        assert_ne!(g.players[0].fleet, g.players[1].fleet, "rakibin radarına bakıp kopya çekilmesin");
    }

    #[test]
    fn nisan_soru_ve_ates() {
        let mut g = combat(Difficulty::Orta);
        known(&mut g, 0);
        tap(&mut g, 0, 1, (2, 1));
        let pk = g.players[0].pick.clone().unwrap();
        assert_eq!(pk.at, (2, 1));
        assert_eq!(pk.options.len(), 3);
        assert!(g.players[0].marks.is_empty(), "koordinat seçilmeden ateş yok");
        pick(&mut g, 0, 2, (2, 1));
        let pl = &g.players[0];
        assert_eq!((pl.hits, pl.score, pl.marks.len()), (1, HIT_POINTS, 1));
        assert!(pl.pick.is_none());
        assert_eq!(pl.shots[0].outcome, Outcome::Hit(0));
        // boş
        shoot(&mut g, 0, (0, 0));
        assert_eq!(g.players[0].empties, 1);
        assert_eq!(g.players[0].shots[1].outcome, Outcome::Empty);
        assert_eq!(g.players[1].score, 0);
    }

    #[test]
    fn yanlis_koordinat_kilitler_ates_etmez() {
        let mut g = combat(Difficulty::Usta);
        known(&mut g, 0);
        tap(&mut g, 0, 1, (-2, 3));
        let pk = g.players[0].pick.clone().unwrap();
        assert_eq!(pk.options.len(), 4);
        let wrong = *pk.options.iter().find(|o| **o != (-2, 3)).unwrap();
        pick(&mut g, 0, 2, wrong);
        let pl = &g.players[0];
        assert_eq!((pl.wrong, pl.hits, pl.marks.len()), (1, 0, 0));
        assert!(pl.lock > 0.0 && pl.pick.is_none());
        assert!(pl.msg.as_ref().unwrap().0.contains("(-2, 3)"), "doğrusu gösterilir");
        assert!(g.cues.contains(&Cue::Say("Hatalı koordinat!")));
        // kilitliyken nişan alınamaz
        tap(&mut g, 0, 3, (-2, 3));
        assert!(g.players[0].pick.is_none());
        // rakip etkilenmez
        tap(&mut g, 1, 4, (0, 0));
        assert!(g.players[1].pick.is_some());
        for _ in 0..11 {
            g.update(0.1);
        }
        shoot(&mut g, 0, (-2, 3));
        assert_eq!(g.players[0].hits, 1);
    }

    #[test]
    fn batirma_ve_filo_yok_edilince_kazanir() {
        let mut g = combat(Difficulty::Orta);
        known(&mut g, 1);
        for at in [(1, 1), (2, 1)] {
            shoot(&mut g, 1, at);
        }
        assert_eq!(g.players[1].sunk(), 0);
        shoot(&mut g, 1, (3, 1));
        assert_eq!(g.players[1].sunk(), 1);
        assert!(g.players[1].msg.as_ref().unwrap().0.contains("KRUVAZÖR BATTI"));
        assert!(g.cues.contains(&Cue::Say("Gemi batırıldı!")));
        assert_eq!(g.players[1].score, 3 * HIT_POINTS + SINK_BONUS);
        assert_eq!(g.state, State::Combat);
        shoot(&mut g, 1, (-2, 3));
        shoot(&mut g, 1, (-2, 4));
        assert!(matches!(g.state, State::MatchOver { .. }));
        assert_eq!((g.finisher, g.winner()), (Some(1), Some(1)));
        assert!(g.cues.contains(&Cue::Say("Filo yok edildi!")));
    }

    #[test]
    fn ayni_noktaya_ikinci_atis_yok() {
        let mut g = combat(Difficulty::Kolay);
        known(&mut g, 0);
        shoot(&mut g, 0, (5, 5));
        tap(&mut g, 0, 1, (5, 5));
        assert!(g.players[0].pick.is_none());
        assert!(g.players[0].msg.as_ref().unwrap().0.contains("zaten"));
        assert_eq!(g.players[0].marks.len(), 1);
    }

    #[test]
    fn surukleyip_kaldirinca_soru() {
        let mut g = combat(Difficulty::Orta);
        let pl = plane(0, g.difficulty);
        g.touch(TouchEvent::Down { id: 7, player: 0, pos: pl.to_screen((0, 0)) });
        assert_eq!(g.players[0].aim.unwrap().at, Some((0, 0)));
        g.touch(TouchEvent::Move { id: 7, pos: pl.to_screen_f(-3.3, 4.2) });
        assert_eq!(g.players[0].aim.unwrap().at, Some((-3, 4)));
        assert!(g.players[0].pick.is_none(), "kalkmadan soru yok");
        g.touch(TouchEvent::Up { id: 7 });
        assert_eq!(g.players[0].pick.as_ref().unwrap().at, (-3, 4));
        // radar dışında kalkan parmak soru açmaz (ve eski soruyu kapatır)
        g.touch(TouchEvent::Down { id: 8, player: 0, pos: pl.to_screen((1, -4)) });
        g.touch(TouchEvent::Move { id: 8, pos: pl.to_screen_f(9.0, 0.0) });
        g.touch(TouchEvent::Up { id: 8 });
        assert!(g.players[0].pick.is_none());
    }

    #[test]
    fn iki_oyuncu_ayni_anda() {
        let mut g = combat(Difficulty::Kolay);
        known(&mut g, 0);
        known(&mut g, 1);
        let (p0, p1) = (plane(0, g.difficulty), plane(1, g.difficulty));
        g.touch(TouchEvent::Down { id: 1, player: 0, pos: p0.to_screen((1, 1)) });
        g.touch(TouchEvent::Down { id: 2, player: 1, pos: p1.to_screen((2, 1)) });
        // 1. oyuncunun ikinci parmağı nişanı bozmaz
        g.touch(TouchEvent::Down { id: 3, player: 0, pos: p0.to_screen((0, 0)) });
        g.touch(TouchEvent::Up { id: 3 });
        g.touch(TouchEvent::Up { id: 2 });
        g.touch(TouchEvent::Up { id: 1 });
        pick(&mut g, 1, 5, (2, 1));
        pick(&mut g, 0, 4, (1, 1));
        assert_eq!((g.players[0].hits, g.players[1].hits), (1, 1));
        assert_eq!(g.players[0].marks[0].0, (1, 1));
    }

    #[test]
    fn sure_bitince_batan_sonra_isabet() {
        let mut g = combat(Difficulty::Orta);
        known(&mut g, 0);
        known(&mut g, 1);
        shoot(&mut g, 0, (1, 1));
        shoot(&mut g, 0, (2, 1));
        shoot(&mut g, 1, (-2, 3));
        shoot(&mut g, 1, (-2, 4));
        g.remaining = 0.05;
        g.update(0.1);
        assert!(matches!(g.state, State::MatchOver { .. }));
        assert_eq!(g.finisher, None);
        assert_eq!(g.winner(), Some(1), "2 isabet ama batan yok < 1 batan");
    }

    #[test]
    fn sonuc_ogutleri() {
        let mut g = combat(Difficulty::Kolay);
        known(&mut g, 0);
        known(&mut g, 1);
        assert_eq!(g.end_message(0).0, "Hiç atış yapmadın!");
        shoot(&mut g, 0, (1, 1));
        shoot(&mut g, 0, (2, 1));
        shoot(&mut g, 1, (1, 1));
        assert_eq!(g.end_message(0), ("Hiç koordinat hatası yok!", true));
        assert_eq!(g.end_message(1).0, "Hiç hata yok, daha hızlı olmalısın!");
        tap(&mut g, 1, 9, (5, 5));
        let w = *g.players[1].pick.as_ref().unwrap().options.iter().find(|o| **o != (5, 5)).unwrap();
        pick(&mut g, 1, 10, w);
        assert_eq!(g.end_message(1).0, "Daha hızlı ve daha dikkatli olmalısın!");
        assert_eq!(g.players[1].mistakes.len(), 1);
    }
}
