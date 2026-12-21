mod art;
mod audio;
#[allow(dead_code)]
mod broadcast;
mod classic;
mod dealer;
mod duel;
mod lan;
mod objects;
mod playback;
#[allow(dead_code)]
mod poker;
mod screen;
#[allow(dead_code)]
mod stats;
mod strategy;

use crate::{
    duel::{Career, Input, Mode, Session},
    screen::Screen,
};
use gizlet_device_input::{Button, InputConfig};
use raylib_sys as rl;
use std::{fs, path::PathBuf, time::Instant};
#[cfg(test)]
mod tests;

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
    if args.iter().any(|s| s == "--classic") {
        return classic::run();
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
        Career::load(&path).ok()
    } else {
        None
    };
    let can_save = profile.is_some();
    let mut lan = lan::App::new(can_save);
    lan.active = !smoke;
    #[cfg(target_os = "macos")]
    if args.iter().any(|arg| arg == "--local-seat") {
        lan.local_guest()?;
    }
    let mut state = Session::new(profile.unwrap_or_default());
    let mut input = gizlet_device_input::Input::new(InputConfig::load());
    let mut screen = Screen::new();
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
            (640, 480)
        } else {
            (1024, 768)
        };
        rl::InitWindow(w, h, c"巅峰牌桌 2.1  ·  局域网对战".as_ptr());
        if !rl::IsWindowReady() {
            return Err("Game window unavailable".into());
        }
        #[cfg(target_os = "macos")]
        if args.iter().any(|arg| arg == "--local-seat") {
            rl::SetWindowTitle(c"巅峰牌桌 2.1  ·  本机玩家".as_ptr());
            rl::SetWindowSize(768, 576);
            let monitor = rl::GetCurrentMonitor();
            rl::SetWindowPosition((rl::GetMonitorWidth(monitor) - 782).max(0), 92);
        }
        rl::SetWindowMinSize(640, 480);
        rl::SetTargetFPS(30);
        rl::SetExitKey(0);
        let audio = audio::Audio::open();
        let texture = rl::LoadTextureFromImage(rl::Image {
            data: screen.art.buffer.data_mut().as_mut_ptr().cast(),
            width: art::WIDTH as i32,
            height: art::HEIGHT as i32,
            mipmaps: 1,
            format: 7,
        });
        rl::SetTextureFilter(texture, 1);
        let mut last_time = Instant::now();
        let mut frames = 0;
        let mut pointer = false;
        let mut dragging = false;
        while !rl::WindowShouldClose() && !lan.exit {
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
            if lan.active {
                lan.tick(seconds);
            }
            #[cfg(target_os = "macos")]
            if lan_smoke {
                lan.smoke_step(frames, args.iter().any(|s| s == "--local-seat"))?;
            }
            let frame = input.read(rl::GetTime(), false);
            let mut used = false;
            if lan.active && focused && lan.entering() {
                let mut ch = rl::GetCharPressed();
                while ch > 0 {
                    if let Some(c) = char::from_u32(ch as u32) {
                        lan.typed(c);
                    }
                    ch = rl::GetCharPressed();
                }
                if rl::IsKeyPressed(rl::KeyboardKey::KEY_BACKSPACE as i32) {
                    lan.erase();
                    used = true;
                }
            }
            for &(button, event) in &bindings {
                let index = button as usize;
                let down = frame.active(button);
                let held = &mut holding[index];
                let repeat = (state.page == duel::Page::Amount || lan.editing_amount())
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
                    if lan.active && event != Input::Sound {
                        lan.key(event);
                    } else if event == Input::Sound && !can_save {
                        state.career.muted = !state.career.muted;
                    } else {
                        state.key(event);
                    }
                    used = true;
                }
                previous[index] = down;
            }
            let mouse = rl::GetMousePosition();
            let across = ((mouse.x - dest.x) / scale).floor() as i32;
            let down = ((mouse.y - dest.y) / scale).floor() as i32;
            let target = if lan.active {
                None
            } else {
                screen::hit(&state, across, down)
            };
            let hovering = if lan.active {
                lan.hit(across, down)
            } else {
                target.is_some()
            };
            if hovering != pointer {
                pointer = hovering;
                rl::SetMouseCursor(if pointer {
                    rl::MouseCursor::MOUSE_CURSOR_POINTING_HAND
                } else {
                    rl::MouseCursor::MOUSE_CURSOR_DEFAULT
                } as i32);
            }
            let left = rl::MouseButton::MOUSE_BUTTON_LEFT as i32;
            if !focused || state.page != duel::Page::Amount || !rl::IsMouseButtonDown(left) {
                dragging = false;
            }
            if focused && !used {
                if rl::IsMouseButtonPressed(rl::MouseButton::MOUSE_BUTTON_RIGHT as i32)
                    && (lan.active || state.page != duel::Page::Harbor)
                {
                    if lan.active {
                        lan.key(Input::Back);
                    } else {
                        state.key(Input::Back);
                    }
                    used = true;
                } else if rl::IsMouseButtonPressed(left) {
                    if lan.active {
                        lan.click(across, down);
                        used = true;
                    } else if let Some(control) = target {
                        dragging = matches!(control, screen::Target::Slider(_));
                        control.select(&mut state);
                        used = true;
                    }
                } else if dragging {
                    screen::slider(across).select(&mut state);
                }
            }
            if state.leave {
                state.leave = false;
                lan.active = true;
            }
            if !used && focused && !lan.active {
                state.tick(seconds);
            }
            if smoke {
                match frames {
                    3 => state.enter(
                        if tournament_smoke {
                            Mode::Tournament
                        } else {
                            Mode::Final
                        },
                        23,
                    ),
                    10 => state.key(Input::Ok),
                    15 => state.key(Input::Book),
                    17 => state.key(Input::Right),
                    20 => state.key(Input::Back),
                    23 => state.key(Input::Back),
                    25 => state.key(Input::Up),
                    26 => state.key(Input::Ok),
                    28 => state.key(Input::Right),
                    29 => state.key(Input::Ok),
                    _ => {}
                }
            }
            if let Some(cue) = lan.cue.take().or_else(|| state.cue.take()) {
                audio.play(cue, state.career.muted);
            }
            if state.changed {
                state.save_error = state.career.save(&path).is_err();
                state.changed = false;
            }
            if lan.active {
                screen.multiplayer(&lan);
            } else {
                screen.draw(&state);
            }
            rl::UpdateTexture(texture, screen.art.buffer.data().as_ptr().cast());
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
                    width: 1280.,
                    height: 960.,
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
        if state.save_error {
            state.career.save(&path)?;
        }
        drop(audio);
        rl::UnloadTexture(texture);
        rl::CloseWindow();
        #[cfg(target_os = "macos")]
        if lan_smoke && !lan.finished_smoke() {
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
    if lan.classic {
        drop(screen);
        drop(lock);
        return classic::run();
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Summit Table: {error}");
        std::process::exit(1);
    }
}
