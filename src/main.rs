mod art;
mod audio;
#[allow(dead_code)]
mod broadcast;
mod classic;
mod dealer;
mod duel;
mod harbor;
mod lan;
mod legacy;
mod objects;
mod playback;
#[allow(dead_code)]
mod poker;
mod screen;
#[allow(dead_code)]
mod stats;
mod strategy;

use crate::{
    duel::{Career, Input, Mode},
    screen::Screen,
};
use gizlet_device_input::{Button, InputConfig};
use raylib_sys as rl;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    time::Instant,
};
#[cfg(test)]
mod tests;

struct SaveState {
    latest: Option<Vec<u8>>,
    closed: bool,
    error: bool,
}

struct SaveWorker {
    state: Arc<(Mutex<SaveState>, Condvar)>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl SaveWorker {
    fn start(path: PathBuf) -> Self {
        let state = Arc::new((
            Mutex::new(SaveState {
                latest: None,
                closed: false,
                error: false,
            }),
            Condvar::new(),
        ));
        let worker_state = Arc::clone(&state);
        let thread = std::thread::Builder::new()
            .name("career-save".into())
            .spawn(move || {
                let (lock, signal) = &*worker_state;
                loop {
                    let payload = {
                        let mut guard = lock.lock().unwrap();
                        while guard.latest.is_none() && !guard.closed {
                            guard = signal.wait(guard).unwrap();
                        }
                        if let Some(bytes) = guard.latest.take() {
                            bytes
                        } else {
                            break;
                        }
                    };
                    let failed = write_atomic(&path, &payload).is_err();
                    let mut guard = lock.lock().unwrap();
                    guard.error = failed;
                }
            })
            .ok();
        Self { state, thread }
    }

    fn enqueue(&self, career: &Career, path: &Path) -> bool {
        let Ok(bytes) = serde_json::to_vec(career) else {
            return true;
        };
        if self.thread.is_none() {
            return write_atomic(path, &bytes).is_err();
        }
        let (lock, signal) = &*self.state;
        let mut guard = lock.lock().unwrap();
        guard.latest = Some(bytes);
        let error = guard.error;
        signal.notify_one();
        error
    }

    fn has_error(&self) -> bool {
        self.state.0.lock().unwrap().error
    }

    fn finish(mut self) -> bool {
        {
            let (lock, signal) = &*self.state;
            let mut guard = lock.lock().unwrap();
            guard.closed = true;
            signal.notify_one();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        self.state.0.lock().unwrap().error
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let folder = path.parent().unwrap();
    fs::create_dir_all(folder)?;
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args
        .get(1)
        .is_some_and(|arg| arg == "--capture-final" || arg == "--film-final")
    {
        let folder = args
            .get(2)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("captures"));
        return playback::capture_final(&folder, args[1] == "--film-final");
    }
    if args
        .get(1)
        .is_some_and(|arg| arg == "--capture-tournament" || arg == "--film-tournament")
    {
        let folder = args
            .get(2)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("captures"));
        return playback::capture_tournament(&folder, args[1] == "--film-tournament");
    }
    if args
        .get(1)
        .is_some_and(|arg| arg == "--capture" || arg == "--film")
    {
        let folder = args
            .get(2)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("captures"));
        return playback::capture(&folder, args[1] == "--film");
    }
    if args.get(1).is_some_and(|arg| arg == "--simulate") {
        return playback::simulate();
    }
    let tournament_smoke = args.iter().any(|arg| arg == "--smoke-tournament");
    let smoke = tournament_smoke || args.iter().any(|arg| arg == "--smoke");
    let lan_smoke = cfg!(target_os = "macos") && args.iter().any(|s| s == "--smoke-lan");
    let temporary = if smoke || lan_smoke {
        Some(tempfile::tempdir()?)
    } else {
        None
    };
    let path = temporary
        .as_ref()
        .map(|folder| folder.path().join("career.json"))
        .unwrap_or_else(|| duel::location("SummitTable-LAN-21"));
    // Only the first window may write the local career. Network seats are session-only.
    let lock = fs::create_dir_all(path.parent().unwrap()).and_then(|_| {
        let lock = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)?;
        Ok(lock)
    });
    let profile = if lock.is_ok() {
        let mut career = Career::load(&path).ok();
        if temporary.is_none() && !path.try_exists()? {
            if let Some(new) = &mut career {
                if legacy::import_legacy(new, &classic::profile::location()) {
                    new.save(&path)?;
                }
            }
        }
        career
    } else {
        None
    };
    let mut game = harbor::Harbor::new(profile);
    game.lobby.active = !smoke;
    #[cfg(target_os = "macos")]
    if args.iter().any(|arg| arg == "--local-seat") {
        game.lobby.local_guest()?;
    }
    let mut input = gizlet_device_input::Input::new(InputConfig::load());
    let bindings = [
        (Button::Left, Input::Left),
        (Button::Right, Input::Right),
        (Button::Up, Input::Up),
        (Button::Down, Input::Down),
        (Button::A, Input::Ok),
        (Button::B, Input::Back),
        (Button::X, Input::Sound),
        (Button::Y, Input::Book),
        (Button::L1, Input::Lower),
        (Button::R1, Input::Boost),
    ];
    let mut previous = [false; 16];
    let mut holding = [0f32; 16];
    let saver = if lock.is_ok() {
        Some(SaveWorker::start(path.clone()))
    } else {
        None
    };
    unsafe {
        let flags = if cfg!(feature = "gizlet-os") {
            rl::ConfigFlags::FLAG_FULLSCREEN_MODE as u32
        } else {
            rl::ConfigFlags::FLAG_WINDOW_RESIZABLE as u32
                | rl::ConfigFlags::FLAG_WINDOW_HIGHDPI as u32
                | rl::ConfigFlags::FLAG_WINDOW_ALWAYS_RUN as u32
        };
        rl::SetConfigFlags(flags);
        let (w, h) = if cfg!(feature = "gizlet-os") {
            (0, 0)
        } else {
            (1024, 768)
        };
        rl::InitWindow(w, h, c"巅峰牌桌 2.3  ·  海港邀请赛".as_ptr());
        if !rl::IsWindowReady() {
            return Err("Game window unavailable".into());
        }
        #[cfg(target_os = "macos")]
        if args.iter().any(|arg| arg == "--local-seat") {
            rl::SetWindowTitle(c"巅峰牌桌 2.3  ·  海港邀请赛 · 本机玩家".as_ptr());
            rl::SetWindowSize(768, 576);
            let monitor = rl::GetCurrentMonitor();
            rl::SetWindowPosition((rl::GetMonitorWidth(monitor) - 782).max(0), 92);
        }
        rl::SetWindowMinSize(640, 480);
        rl::SetTargetFPS(60);
        rl::SetExitKey(0);
        let render_scale = if cfg!(feature = "gizlet-os") {
            let sw = rl::GetScreenWidth();
            let sh = rl::GetScreenHeight();
            if sw <= 640 && sh <= 480 {
                0.5
            } else if sw <= 1024 && sh <= 768 {
                0.75
            } else {
                1.0
            }
        } else {
            1.0
        };
        let mut screen = Screen::with_scale(render_scale);
        let tex_w = screen.art.pixel_width() as i32;
        let tex_h = screen.art.pixel_height() as i32;
        let audio = audio::Audio::open();
        let texture = rl::LoadTextureFromImage(rl::Image {
            data: screen.art.buffer.data_mut().as_mut_ptr().cast(),
            width: tex_w,
            height: tex_h,
            mipmaps: 1,
            format: 7,
        });
        let exact_fit = cfg!(feature = "gizlet-os")
            && rl::GetScreenWidth() == tex_w
            && rl::GetScreenHeight() == tex_h;
        rl::SetTextureFilter(texture, if exact_fit { 0 } else { 1 });
        let mut last_time = Instant::now();
        let mut frames = 0;
        let mut pointer = false;
        let mut dragging = false;
        let mut last_render_key: Option<u64> = None;
        while !rl::WindowShouldClose() && !game.lobby.exit {
            let clock = Instant::now();
            let seconds = (clock - last_time).as_secs_f32().min(0.10);
            last_time = clock;
            let width = rl::GetScreenWidth() as f32;
            let height = rl::GetScreenHeight() as f32;
            let scale = (width / 1280.).min(height / 960.).max(0.001);
            let dest = rl::Rectangle {
                x: (width - scale * 1280.) / 2.,
                y: (height - scale * 960.) / 2.,
                width: scale * 1280.,
                height: scale * 960.,
            };
            let focused = cfg!(feature = "gizlet-os") || rl::IsWindowFocused();
            game.tick(seconds, focused);
            #[cfg(target_os = "macos")]
            if lan_smoke {
                game.lobby
                    .smoke_step(frames, args.iter().any(|s| s == "--local-seat"))?;
            }
            let frame = input.read(rl::GetTime(), false);
            let mut used = false;
            if game.lobby.active && focused && game.lobby.entering() {
                let mut ch = rl::GetCharPressed();
                while ch > 0 {
                    if let Some(c) = char::from_u32(ch as u32) {
                        game.lobby.typed(c);
                    }
                    ch = rl::GetCharPressed();
                }
                if rl::IsKeyPressed(rl::KeyboardKey::KEY_BACKSPACE as i32) {
                    game.lobby.erase();
                    used = true;
                }
            }
            for &(button, event) in &bindings {
                let index = button as usize;
                let down = frame.active(button);
                let held = &mut holding[index];
                let repeat = (game.solo.page == duel::Page::Amount || game.lobby.editing_amount())
                    && matches!(event, Input::Left | Input::Right | Input::Up | Input::Down);
                if !down {
                    *held = 0.;
                } else {
                    *held += seconds;
                }
                if focused && !used && down && (!previous[index] || repeat && *held > 0.37) {
                    if previous[index] {
                        *held = 0.28;
                    }
                    game.key(event);
                    used = true;
                }
                previous[index] = down;
            }
            let mouse = rl::GetMousePosition();
            let across = ((mouse.x - dest.x) / scale).floor() as i32;
            let down = ((mouse.y - dest.y) / scale).floor() as i32;
            let hovering = game.hit(across, down);
            if hovering != pointer {
                pointer = hovering;
                rl::SetMouseCursor(if pointer {
                    rl::MouseCursor::MOUSE_CURSOR_POINTING_HAND
                } else {
                    rl::MouseCursor::MOUSE_CURSOR_DEFAULT
                } as i32);
            }
            let left = rl::MouseButton::MOUSE_BUTTON_LEFT as i32;
            if !focused || game.solo.page != duel::Page::Amount || !rl::IsMouseButtonDown(left) {
                dragging = false;
            }
            if focused && !used {
                if rl::IsMouseButtonPressed(rl::MouseButton::MOUSE_BUTTON_RIGHT as i32)
                    && (!game.lobby.active || !game.lobby.at_home())
                {
                    game.key(Input::Back);
                } else if rl::IsMouseButtonPressed(left) {
                    dragging = game.click(across, down);
                } else if dragging {
                    game.slide(across);
                }
            }
            if smoke {
                match frames {
                    3 => game.solo.enter(
                        if tournament_smoke {
                            Mode::Tournament
                        } else {
                            Mode::Final
                        },
                        23,
                    ),
                    10 => game.solo.key(Input::Ok),
                    15 => game.solo.key(Input::Book),
                    17 => game.solo.key(Input::Right),
                    20 => game.solo.key(Input::Back),
                    23 => game.solo.key(Input::Back),
                    25 => game.solo.key(Input::Up),
                    26 => game.solo.key(Input::Ok),
                    28 => game.solo.key(Input::Right),
                    29 => game.solo.key(Input::Ok),
                    _ => {}
                }
            }
            if let Some(cue) = game.lobby.cue.take().or_else(|| game.solo.cue.take()) {
                audio.play(cue, game.solo.career.muted);
            }
            if let Some(worker) = &saver {
                if game.solo.changed {
                    game.solo.save_error = worker.enqueue(&game.solo.career, &path);
                    game.solo.changed = false;
                } else {
                    game.solo.save_error = worker.has_error();
                }
            }
            let render_key = game.render_key();
            if last_render_key != Some(render_key) {
                game.draw(&mut screen);
                rl::UpdateTexture(texture, screen.art.buffer.data().as_ptr().cast());
                last_render_key = Some(render_key);
            }
            rl::BeginDrawing();
            rl::ClearBackground(rl::Color {
                r: 5,
                g: 6,
                b: 10,
                a: 255,
            });
            rl::DrawTexturePro(
                texture,
                rl::Rectangle {
                    x: 0.,
                    y: 0.,
                    width: tex_w as f32,
                    height: tex_h as f32,
                },
                dest,
                rl::Vector2 { x: 0., y: 0. },
                0.,
                rl::Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
            );
            rl::EndDrawing();
            frames += 1;
            if smoke && frames >= 36 {
                break;
            }
        }
        let worker_failed = saver.map_or(false, SaveWorker::finish);
        if game.solo.save_error || worker_failed {
            game.solo.career.save(&path)?;
        }
        drop(audio);
        rl::UnloadTexture(texture);
        rl::CloseWindow();
        #[cfg(target_os = "macos")]
        if lan_smoke && !game.lobby.finished_smoke() {
            return Err("LAN window test did not finish".into());
        }
        if smoke {
            let saved = Career::load(&path)?;
            let complete = if tournament_smoke {
                saved.tournament.is_some()
            } else {
                saved.duel.is_some() && saved.finals.is_some()
            };
            if frames < 36 || !complete {
                return Err("Incomplete smoke test".into());
            }
            println!("Window smoke passed: {frames} frames, required modes saved and reloaded");
        }
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Summit Table: {error}");
        std::process::exit(1);
    }
}
