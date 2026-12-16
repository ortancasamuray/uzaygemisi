//! Uzay Gemisi Koordinat Savaşı: dokunmatik tahtalar için iki kişilik bölünmüş
//! ekran kartezyen düzlem oyunu (Amiral Battı kurallarıyla).
//!
//! Kullanım:
//!   uzaygemisi                       tam ekran
//!   UZAY_PENCERE=1 uzaygemisi        1600×900 pencerede (geliştirme)
//!   uzaygemisi --onizleme DİZİN      pencere açmadan örnek kareleri PNG olarak yazar
//!   uzaygemisi --anons-listesi       anons metinleri (tools/anons_uret.py için)
//!
//! Fare tek parmak gibi çalışır. Klavye: M ses, S süre (3/5 dk), menüde 1 2 3,
//! Enter tekrar oyna, Esc menü/çıkış, F11 tam ekran.
//!
//! Ses: efektler program içinde üretilir, anonslar hazır kayıtlardan
//! (yoksa espeak-ng). `UZAY_SESSIZ=1` ses aygıtını hiç açmaz. Menüdeki SES
//! düğmesinin durumu `~/.config/uzaygemisi/sessiz` dosyasıyla hatırlanır.

mod canvas;
mod cartesian;
mod fleet;
mod game;
mod input;
mod render;
mod sound;

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use game::{Game, State};
use canvas::{Canvas, TextEngine};
use input::{Phase, TouchRouter, MOUSE_ID};
use canvas::V2;
use cartesian::Difficulty;
use render::{H, W};

const FRAME: Duration = Duration::from_micros(16_667);

struct Gfx {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

struct App {
    gfx: Option<Gfx>,
    canvas: Canvas,
    game: Game,
    router: TouchRouter,
    size: (u32, u32),
    cursor: PhysicalPosition<f64>,
    mouse_down: bool,
    last: Instant,
    next_frame: Instant,
    audio: Option<sound::Audio>,
    was_menu: bool,
    sound_on: bool,
    stats: Option<(Instant, u32, Duration)>,
    /// Menü hareketsizdir: yalnız bir şey değişince yeniden çizilir.
    dirty: bool,
    drawn_menu: Option<(bool, u32)>,
    last_draw: Instant,
}

impl App {
    fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        self.size = (w, h);
        self.router.clear();
        for p in &mut self.game.players {
            p.aim = None;
        }
        if let Some(g) = &mut self.gfx {
            if let (Some(nw), Some(nh)) = (NonZeroU32::new(w), NonZeroU32::new(h)) {
                let _ = g.surface.resize(nw, nh);
            }
        }
    }

    fn to_virtual(&self, x: f64, y: f64) -> V2 {
        cartesian::window_to_virtual(x, y, self.size.0, self.size.1)
    }

    fn touch(&mut self, id: u64, phase: Phase, x: f64, y: f64) {
        self.dirty = true;
        let pos = self.to_virtual(x, y);
        if let Some(ev) = self.router.handle(id, phase, pos) {
            self.game.touch(ev);
        }
    }

    fn key(&mut self, code: KeyCode, el: &ActiveEventLoop) {
        self.dirty = true;
        let g = &mut self.game;
        match code {
            KeyCode::Escape => {
                if g.escape() {
                    el.exit();
                }
            }
            KeyCode::F11 => {
                if let Some(gfx) = &self.gfx {
                    let fs = gfx.window.fullscreen().is_some();
                    gfx.window.set_fullscreen(if fs { None } else { Some(Fullscreen::Borderless(None)) });
                }
            }
            KeyCode::KeyM => g.sound_on = !g.sound_on,
            KeyCode::KeyS if g.state == State::Menu => g.toggle_duration(),
            KeyCode::Digit1 if g.state == State::Menu => g.start_match(Difficulty::Kolay),
            KeyCode::Digit2 if g.state == State::Menu => g.start_match(Difficulty::Orta),
            KeyCode::Digit3 if g.state == State::Menu => g.start_match(Difficulty::Usta),
            KeyCode::Enter => {
                if let State::MatchOver { t } = g.state {
                    if t >= game::OVER_LOCK {
                        g.start_match(g.difficulty);
                    }
                }
            }
            _ => {}
        }
    }

    fn flush_audio(&mut self) {
        let in_menu = self.game.state == State::Menu;
        if let Some(a) = &self.audio {
            if in_menu && !self.was_menu {
                a.hush();
            }
            if self.game.sound_on {
                for cue in &self.game.cues {
                    a.play(cue);
                }
            }
        }
        self.game.cues.clear();
        self.was_menu = in_menu;
        if self.game.sound_on != self.sound_on {
            self.sound_on = self.game.sound_on;
            save_sound_setting(self.sound_on);
        }
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        self.game.update(dt);
        self.flush_audio();
        let menu_sig = (self.game.state == State::Menu).then_some(self.game.menu_signature());
        // (pencere yeniden görünür olduğunda da dolsun diye saniyede bir yine çizilir)
        if menu_sig.is_some() && menu_sig == self.drawn_menu && !self.dirty && self.last_draw.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.last_draw = now;
        self.drawn_menu = menu_sig;
        self.dirty = false;
        render::draw(&mut self.canvas, &self.game);
        let (w, h) = self.size;
        if let Some(g) = &mut self.gfx {
            if let Ok(mut buf) = g.surface.buffer_mut() {
                if buf.len() == (w * h) as usize {
                    self.canvas.present(&mut buf, w as usize, h as usize);
                    let _ = buf.present();
                }
            }
        }
        if let Some((since, frames, total)) = &mut self.stats {
            *frames += 1;
            *total += now.elapsed();
            if since.elapsed() >= Duration::from_secs(1) {
                let n = (*frames).max(1);
                eprintln!("{} kare/sn, kare başına {:.1} ms", n, total.as_secs_f64() * 1000.0 / n as f64);
                (*since, *frames, *total) = (Instant::now(), 0, Duration::ZERO);
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let windowed = std::env::var_os("UZAY_PENCERE").is_some();
        let mut attrs = Window::default_attributes().with_title("Uzay Gemisi Koordinat Savaşı");
        #[cfg(target_os = "linux")]
        {
            use winit::platform::wayland::WindowAttributesExtWayland;
            attrs = attrs.with_name("uzaygemisi", "uzaygemisi");
        }
        attrs = if windowed {
            attrs.with_inner_size(LogicalSize::new(1600.0, 900.0))
        } else {
            attrs.with_fullscreen(Some(Fullscreen::Borderless(None)))
        };
        let window = Rc::new(el.create_window(attrs).expect("pencere açılamadı"));
        let context = softbuffer::Context::new(window.clone()).expect("softbuffer bağlamı");
        let surface = softbuffer::Surface::new(&context, window.clone()).expect("softbuffer yüzeyi");
        let size = window.inner_size();
        self.gfx = Some(Gfx { window: window.clone(), surface });
        self.resize(size.width, size.height);
        window.request_redraw();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                self.dirty = true;
                self.resize(s.width, s.height);
            }
            WindowEvent::Touch(t) => {
                let phase = match t.phase {
                    TouchPhase::Started => Phase::Down,
                    TouchPhase::Moved => Phase::Move,
                    TouchPhase::Ended => Phase::Up,
                    TouchPhase::Cancelled => Phase::Cancel,
                };
                self.touch(t.id, phase, t.location.x, t.location.y);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = position;
                if self.mouse_down {
                    self.touch(MOUSE_ID, Phase::Move, position.x, position.y);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let pressed = state == ElementState::Pressed;
                if pressed && !self.router.mouse_allowed() {
                    return;
                }
                if pressed == self.mouse_down {
                    return;
                }
                self.mouse_down = pressed;
                let (x, y) = (self.cursor.x, self.cursor.y);
                self.touch(MOUSE_ID, if pressed { Phase::Down } else { Phase::Up }, x, y);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    if let PhysicalKey::Code(code) = event.physical_key {
                        if !event.repeat {
                            self.key(code, el);
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.frame();
                if self.game.quit {
                    el.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_frame {
            if let Some(g) = &self.gfx {
                g.window.request_redraw();
            }
            self.next_frame += FRAME;
            if self.next_frame < now {
                self.next_frame = now + FRAME;
            }
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

fn mute_file() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("uzaygemisi").join("sessiz"))
}

fn save_sound_setting(on: bool) {
    let Some(f) = mute_file() else { return };
    if on {
        let _ = std::fs::remove_file(&f);
    } else {
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&f, b"");
    }
}

fn seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
}

/// Pencere açmadan örnek oyun anlarını PNG olarak kaydeder.
fn preview(dir: &str) -> Result<(), String> {
    use input::TouchEvent;
    use render::{pick_layout, plane};
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut canvas = Canvas::new(W as u32, H as u32, TextEngine::load()?);
    let step = |g: &mut Game, secs: f32| {
        let mut t = 0.0;
        while t < secs {
            g.update(1.0 / 60.0);
            t += 1.0 / 60.0;
        }
    };
    let mut save = |g: &Game, name: &str| -> Result<(), String> {
        render::draw(&mut canvas, g);
        let path = format!("{dir}/{name}.png");
        canvas.save_png(&path)?;
        println!("{path}");
        Ok(())
    };
    let aim = |g: &mut Game, p: usize, id: u64, at: (i32, i32)| {
        let pos = plane(p, g.difficulty).to_screen(at);
        g.touch(TouchEvent::Down { id, player: p, pos });
        g.touch(TouchEvent::Up { id });
    };
    // nişan al ve `want` şıkkını seç (yoksa doğrusunu)
    let shoot_as = |g: &mut Game, p: usize, at: (i32, i32), want: Option<(i32, i32)>| {
        aim(g, p, 500, at);
        let Some(pk) = g.players[p].pick.clone() else { return };
        let (_, opts) = pick_layout(p, g.difficulty, pk.at, pk.options.len());
        let i = match want {
            // istenen yanlış şık yoksa başka bir yanlış şık
            Some(w) => pk.options.iter().position(|o| *o == w).or_else(|| pk.options.iter().position(|o| *o != at)).unwrap(),
            None => pk.options.iter().position(|o| *o == at).unwrap(),
        };
        g.touch(TouchEvent::Down { id: 501, player: p, pos: canvas::v2(opts[i].cx(), opts[i].cy()) });
        g.touch(TouchEvent::Up { id: 501 });
    };
    let shoot = |g: &mut Game, p: usize, at: (i32, i32)| shoot_as(g, p, at, None);
    // filonun bir kısmını vur: her gemiden `k` nokta, ve birkaç boş atış
    let play = |g: &mut Game, p: usize, per_ship: &[usize], empties: usize| {
        let ships = g.players[p].fleet.ships.clone();
        for (s, &k) in ships.iter().zip(per_ship) {
            for &c in s.cells.iter().take(k) {
                shoot(g, p, c);
            }
        }
        let (lo, hi) = g.difficulty.range();
        let mut n = 0;
        'o: for x in (lo..=hi).rev() {
            for y in lo..=hi {
                if n >= empties {
                    break 'o;
                }
                if (x + 2 * y).rem_euclid(5) == 0 && g.players[p].fleet.ship_at((x, y)).is_none() && !g.players[p].shot_at((x, y)) {
                    shoot(g, p, (x, y));
                    n += 1;
                }
            }
        }
    };
    if std::env::var_os("UZAY_OLCUM").is_some() {
        let mut c3 = Canvas::new(W as u32, H as u32, TextEngine::load()?);
        let mut gm = Game::new(3);
        let t0 = Instant::now();
        for _ in 0..60 {
            gm.update(1.0 / 60.0);
            render::draw(&mut c3, &gm);
        }
        eprintln!("menü: {:.2} ms/kare", t0.elapsed().as_secs_f64() * 1000.0 / 60.0);
        for d in Difficulty::ALL {
            gm.start_match(d);
            step(&mut gm, game::COUNTDOWN + 1.0);
            play(&mut gm, 1, &[2, 1, 2, 0], 8);
            let pl = plane(0, d);
            gm.touch(TouchEvent::Down { id: 1, player: 0, pos: pl.to_screen((1, 1)) });
            let t0 = Instant::now();
            for _ in 0..60 {
                gm.update(1.0 / 60.0);
                render::draw(&mut c3, &gm);
            }
            eprintln!("{d:?} savaş (durağan): {:.2} ms/kare", t0.elapsed().as_secs_f64() * 1000.0 / 60.0);
            let t0 = Instant::now();
            for i in 0..60 {
                // her kare nişan değişir, ara sıra soru + atış: sahne yeniden çizilir
                gm.touch(TouchEvent::Move { id: 1, pos: pl.to_screen(((i / 10) % 3, 1)) });
                if i % 20 == 19 {
                    let (lo, _) = d.range();
                    shoot(&mut gm, 1, (lo + (i / 20) as i32, lo));
                }
                gm.update(1.0 / 60.0);
                render::draw(&mut c3, &gm);
            }
            eprintln!("{d:?} savaş (nişan + atış): {:.2} ms/kare", t0.elapsed().as_secs_f64() * 1000.0 / 60.0);
            gm.touch(TouchEvent::Up { id: 1 });
        }
    }

    let mut g = Game::new(7);
    step(&mut g, 0.3);
    save(&g, "01-menu")?;
    g.start_match(Difficulty::Kolay);
    step(&mut g, 1.4);
    save(&g, "02-geri-sayim")?;
    step(&mut g, game::COUNTDOWN);
    // Kolay: 1. oyuncu nişan alıyor, 2. oyuncu isabet ettirdi
    play(&mut g, 1, &[1, 0, 0], 4);
    step(&mut g, 2.0);
    play(&mut g, 0, &[0, 0, 0], 3);
    step(&mut g, 2.0);
    let ship = g.players[1].fleet.ships[0].cells[1];
    shoot(&mut g, 1, ship);
    step(&mut g, 0.1);
    let pl0 = plane(0, g.difficulty);
    g.touch(TouchEvent::Down { id: 1, player: 0, pos: pl0.to_screen((2, 3)) });
    save(&g, "03-kolay-nisan-ve-lazer")?;
    step(&mut g, 0.3);
    g.touch(TouchEvent::Up { id: 1 });
    save(&g, "04-kolay-koordinat-sorusu-ve-isabet")?;
    // Orta: batan gemi, koordinat hatası
    let mut o = Game::new(11);
    o.start_match(Difficulty::Orta);
    step(&mut o, game::COUNTDOWN + 1.0);
    play(&mut o, 0, &[2, 3, 0, 1], 9);
    play(&mut o, 1, &[4, 1, 0, 0], 12);
    step(&mut o, 2.0);
    shoot_as(&mut o, 0, (-3, 4), Some((4, -3)));
    step(&mut o, 0.2);
    aim(&mut o, 1, 9, (2, -2));
    save(&o, "05-orta-batan-gemi-ve-koordinat-hatasi")?;
    // Usta: 4 zor şık
    let mut u = Game::new(21);
    u.start_match(Difficulty::Usta);
    step(&mut u, game::COUNTDOWN + 1.0);
    play(&mut u, 0, &[1, 3, 2, 0], 10);
    play(&mut u, 1, &[0, 3, 0, 2], 7);
    step(&mut u, 2.0);
    aim(&mut u, 0, 3, (-2, 4));
    aim(&mut u, 1, 4, (3, -1));
    save(&u, "06-usta-zor-siklar")?;
    // maç sonu: 2. oyuncu filoyu yok etti
    let mut f = Game::new(9);
    f.start_match(Difficulty::Orta);
    step(&mut f, game::COUNTDOWN + 0.1);
    play(&mut f, 0, &[4, 3, 0, 1], 10);
    shoot_as(&mut f, 0, (-3, 4), Some((4, -3)));
    step(&mut f, 1.2);
    play(&mut f, 1, &[4, 3, 2, 2], 14);
    step(&mut f, 3.0);
    save(&f, "07-mac-sonu")?;
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--anons-listesi") {
        for (text, file) in sound::PHRASES {
            println!("{file}\t{text}");
        }
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--onizleme") {
        let dir = args.get(i + 1).map(String::as_str).unwrap_or("uzaygemisi-onizleme");
        if let Err(e) = preview(dir) {
            eprintln!("uzaygemisi: {e}");
            std::process::exit(1);
        }
        return;
    }

    let text = match TextEngine::load() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("uzaygemisi: {e}");
            std::process::exit(1);
        }
    };
    let event_loop = EventLoop::new().expect("olay döngüsü");
    let now = Instant::now();
    let sound_on = !mute_file().is_some_and(|f| f.exists());
    let audio = if std::env::var_os("UZAY_SESSIZ").is_some() { None } else { sound::Audio::open() };
    let mut game = Game::new(seed());
    game.sound_on = sound_on;
    let mut app = App {
        gfx: None,
        canvas: Canvas::new(W as u32, H as u32, text),
        game,
        router: TouchRouter::new(),
        size: (1920, 1080),
        cursor: PhysicalPosition::new(0.0, 0.0),
        mouse_down: false,
        last: now,
        next_frame: now,
        audio,
        was_menu: true,
        sound_on,
        stats: std::env::var_os("UZAY_OLCUM").map(|_| (now, 0, Duration::ZERO)),
        dirty: true,
        drawn_menu: None,
        last_draw: now,
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("uzaygemisi: {e}");
    }
}
