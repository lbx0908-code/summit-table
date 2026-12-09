mod audio;
mod broadcast;
mod dealer;
mod poker;
mod profile;
mod screen;
mod stats;
mod strategy;
#[cfg(test)]
mod tests;
use audio::{Audio, Cue};
use broadcast::{Broadcast, Shot};
use gizlet_device_input::{Button, Input, InputConfig};
use poker::Move;
use profile::{location, now, Profile};
use raylib_sys as rl;
use screen::{Canvas, Page, View};
use std::{fs, path::Path, time::Instant};

fn lobby() -> View {
    View {
        show: Broadcast::default(),
        page: Page::Lobby,
        choice: 0,
        squid: true,
        zh: !std::env::var("GIZLET_LANG")
            .unwrap_or_else(|_| "zh-CN".into())
            .starts_with("en"),
        amount: 0,
        pending: None,
        stats_tab: 0,
        stats_offset: 0,
        stats_from: Page::Lobby,
        stats_detail: false,
        hand_groups: false,
        notice: String::new(),
    }
}
fn turn(view: &mut View, profile: &mut Profile, key: Button) -> bool {
    use Button::*;
    let forward = matches!(key, Down | Right);
    let navigate = matches!(key, Up | Down | Left | Right);
    view.notice.clear();
    if key == Y
        && matches!(
            view.page,
            Page::Lobby | Page::Table | Page::Pause | Page::Result
        )
    {
        view.stats_from = view.page;
        view.page = Page::Stats;
        view.stats_tab = if profile.tour.is_some() { 0 } else { 1 };
        view.stats_offset = 0;
        view.stats_detail = false;
        return true;
    }
    if key == X {
        profile.muted = !profile.muted;
        view.notice = if profile.muted {
            view.text("Sound off", "音效已关闭")
        } else {
            view.text("Sound on", "音效已开启")
        }
        .into();
        return true;
    }
    if view.page == Page::Table && !view.show.shots.is_empty() {
        if key == A {
            view.show.next();
            if view.show.shots.is_empty() && profile.final_replay.is_some() {
                profile.final_replay = None;
                view.page = Page::Result;
            }
        }
        return true;
    }
    match view.page {
        Page::Stats => {
            if view.stats_tab == 2 && matches!(key, Up | Down) {
                view.hand_groups = !view.hand_groups;
            }
            if key == B || key == Y {
                view.page = view.stats_from;
                return true;
            }
            if key == Left || key == Right {
                view.stats_tab = (view.stats_tab + if key == Right { 1 } else { 3 }) % 4;
                view.stats_offset = 0;
                view.stats_detail = false;
            }
            if view.stats_tab == 3 && !profile.history.is_empty() {
                let count = profile.history.len();
                if key == Down {
                    view.stats_offset = (view.stats_offset + 1) % count;
                }
                if key == Up {
                    view.stats_offset = (view.stats_offset + count - 1) % count;
                }
            }
            if key == A {
                view.stats_detail = !view.stats_detail;
            }
        }
        Page::Lobby => {
            if navigate {
                view.choice = (view.choice + if forward { 1 } else { 3 }) % 4;
            }
            if key == B {
                return false;
            }
            if key == A {
                match view.choice {
                    0 => {
                        let new = profile.tour.is_none();
                        if profile.tour.is_none() {
                            let seed = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_nanos() as u64;
                            if !profile.start(view.squid, now(), seed) {
                                return true;
                            }
                        }
                        view.page = Page::Table;
                        view.choice = 1;
                        let tour = profile.tour.as_ref().unwrap();
                        view.show = Broadcast::default();
                        view.show.reset_clock(tour);
                        let hand = tour.hand.as_ref().unwrap();
                        if hand.done {
                            view.show.shots = Broadcast::complete(tour);
                        } else if new {
                            view.show.shots.push_back(Shot::Opening);
                        }
                        for event in hand.all_ins.iter().rev() {
                            view.show.shots.push_front(Shot::AllIn(*event));
                        }
                    }
                    1 => {
                        if profile.tour.is_none() {
                            view.squid = !view.squid;
                        } else {
                            view.notice = view
                                .text(
                                    "Change mode before a new tournament",
                                    "新赛事开始前可更改模式",
                                )
                                .into();
                        }
                    }
                    2 => view.page = Page::Rules,
                    _ => return turn(view, profile, Y),
                }
            }
        }
        Page::Rules => {
            if matches!(key, A | B) {
                view.page = Page::Lobby;
                view.choice = 2;
            }
        }
        Page::Result => {
            if matches!(key, A | B) {
                view.page = Page::Lobby;
                view.choice = 0;
            }
        }
        Page::Pause => {
            if navigate {
                view.choice = 1 - view.choice;
            }
            if key == B || key == A && view.choice == 0 {
                view.page = Page::Table;
                view.choice = 1;
            } else if key == A {
                view.page = Page::Lobby;
                view.choice = 0;
            }
        }
        Page::Table => {
            if key == B {
                view.page = Page::Pause;
                view.choice = 0;
                return true;
            }
            let tour = profile.tour.as_mut().unwrap();
            let hand = tour.hand.as_ref().unwrap();
            if hand.done {
                if key == A {
                    tour.next();
                    view.choice = 1;
                }
            } else if hand.ids[hand.actor] == 0 {
                let count = if hand.may_raise(&tour.chips) { 3 } else { 2 };
                if navigate {
                    view.choice = (view.choice + if forward { 1 } else { count - 1 }) % count;
                }
                if key == A {
                    match view.choice {
                        0 => {
                            tour.play(Move::Fold);
                        }
                        1 => {
                            if hand.due() >= tour.chips[0] && tour.chips[0] > 0 {
                                view.pending = Some(Move::Call);
                                view.page = Page::Confirm;
                                view.choice = 0;
                                return true;
                            }
                            tour.play(Move::Call);
                        }
                        _ => {
                            view.amount = hand.minimum().min(hand.max_bet(&tour.chips));
                            view.page = Page::Raise;
                        }
                    }
                    view.choice = 1;
                }
            }
        }
        Page::Raise => {
            let tour = profile.tour.as_mut().unwrap();
            let hand = tour.hand.as_ref().unwrap();
            let max = hand.max_bet(&tour.chips);
            let change = match key {
                Right => poker::CHIP,
                Left => -poker::CHIP,
                Up => hand.bb,
                Down => -hand.bb,
                _ => 0,
            };
            view.amount = (view.amount + change).clamp(hand.minimum().min(max), max);
            if key == A {
                if view.amount == max {
                    view.pending = Some(Move::Raise(view.amount));
                    view.choice = 0;
                    view.page = Page::Confirm;
                    return true;
                }
                tour.play(Move::Raise(view.amount));
            }
            if matches!(key, A | B) {
                view.page = Page::Table;
                view.choice = 1;
            }
        }
        Page::Confirm => {
            if navigate {
                view.choice = 1 - view.choice;
            }
            if key == B || key == A {
                let action = view.pending.take().unwrap();
                if key == A && view.choice == 1 {
                    profile.tour.as_mut().unwrap().play(action);
                    view.page = Page::Table;
                } else {
                    view.page = if matches!(action, Move::Raise(_)) {
                        Page::Raise
                    } else {
                        Page::Table
                    };
                }
                view.choice = 1;
            }
        }
    }
    true
}
fn capture(dir: &Path, frames: Option<&Path>) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    if let Some(path) = frames {
        fs::create_dir_all(path)?;
    }
    let mut profile = Profile::default();
    let mut view = lobby();
    view.zh = true;
    let mut canvas = Canvas::new(640, 480);
    let save = |canvas: &Canvas, file: &str| canvas.pixels.save_png(dir.join(file)).unwrap();
    canvas.draw(&profile, &view, 0);
    save(&canvas, "lobby.png");
    view.page = Page::Rules;
    canvas.draw(&profile, &view, 0);
    save(&canvas, "rules.png");
    {
        let mut demo = Profile::default();
        demo.start(true, 0, 810);
        let table = demo.tour.as_mut().unwrap();
        for action in [
            Move::Raise(1000),
            Move::Call,
            Move::Fold,
            Move::Raise(3400),
            Move::Call,
        ] {
            assert!(table.play(action));
        }
        view.page = Page::Table;
        view.show.reset_clock(table);
        canvas.draw(&demo, &view, 0);
        save(&canvas, "action-calls.png");
    }
    profile.start(true, 0, 3782);
    let tour = profile.tour.as_mut().unwrap();
    for _ in 0..200 {
        let hand = tour.hand.as_ref().unwrap();
        if hand.done {
            tour.next();
        } else if hand.street > 0 && hand.ids[hand.actor] == 0 {
            break;
        } else if hand.ids[hand.actor] == 0 {
            tour.play(Move::Call);
        } else {
            let action = hand.ai(&tour.chips, &mut tour.dice);
            tour.play(action);
        }
    }
    view.page = Page::Table;
    view.choice = 1;
    view.show.reset_clock(profile.tour.as_ref().unwrap());
    canvas.draw(&profile, &view, 0);
    save(&canvas, "table.png");
    let tour = profile.tour.as_ref().unwrap();
    let hand = tour.hand.as_ref().unwrap();
    view.amount = hand.max_bet(&tour.chips);
    view.page = Page::Raise;
    turn(&mut view, &mut profile, Button::A);
    assert!(view.page == Page::Confirm);
    canvas.draw(&profile, &view, 0);
    save(&canvas, "all-in-confirm.png");
    turn(&mut view, &mut profile, Button::Right);
    turn(&mut view, &mut profile, Button::A);
    let tour = profile.tour.as_mut().unwrap();
    let first = *tour.hand.as_ref().unwrap().all_ins.last().unwrap();
    view.show.shots.push_back(Shot::AllIn(first));
    view.show.elapsed = 0.55;
    canvas.draw(&profile, &view, 0);
    save(&canvas, "all-in.png");
    let tour = profile.tour.as_mut().unwrap();
    while !tour.hand.as_ref().unwrap().done {
        tour.play(Move::Call);
    }
    view.show.shots = Broadcast::complete(tour);
    for event in tour.hand.as_ref().unwrap().all_ins.iter().rev() {
        view.show.shots.push_front(Shot::AllIn(*event));
    }
    let mut seen_reveal = false;
    let mut frame_number = 0;
    while let Some(shot) = view.show.shots.front() {
        if let Some(path) = frames {
            let count = (shot.length() * 12.).ceil() as usize;
            for frame in 0..count {
                view.show.elapsed = frame as f32 / 12.;
                canvas.draw(&profile, &view, 0);
                canvas
                    .pixels
                    .save_png(path.join(format!("{frame_number:04}.png")))
                    .unwrap();
                frame_number += 1;
            }
        }
        let filename = match shot {
            Shot::Reveal(_) if !seen_reveal => {
                seen_reveal = true;
                Some("showdown.png")
            }
            Shot::Compare(_) => Some("best-five.png"),
            Shot::Recap => {
                view.show.elapsed = 1.2;
                canvas.draw(&profile, &view, 0);
                save(&canvas, "showdown.png");
                Some("recap.png")
            }
            _ => None,
        };
        if let Some(filename) = filename {
            view.show.elapsed = 1.2;
            canvas.draw(&profile, &view, 0);
            save(&canvas, filename);
        }
        view.show.next();
    }
    let mut showcase = Profile::default();
    let mut stage_captures = [false; 3];
    for seed in 11..220 {
        showcase.tour = Some(poker::Tour::new(seed % 2 == 0, seed));
        while showcase.tour.as_ref().unwrap().finish.is_none() {
            let tour = showcase.tour.as_ref().unwrap();
            let remaining = tour.before.iter().filter(|&&stack| stack > 0).count();
            for (index, (count, name)) in [(18, "sapphire.png"), (9, "ruby.png"), (2, "crown.png")]
                .into_iter()
                .enumerate()
            {
                if !stage_captures[index] && count == remaining && !tour.hand.as_ref().unwrap().done
                {
                    view.page = Page::Table;
                    view.show.reset_clock(tour);
                    canvas.draw(&showcase, &view, 0);
                    save(&canvas, name);
                    stage_captures[index] = true;
                }
            }
            let tour = showcase.tour.as_mut().unwrap();
            let hand = tour.hand.as_ref().unwrap();
            if hand.done {
                tour.next();
            } else {
                let action = hand.ai(&tour.chips, &mut tour.dice);
                tour.play(action);
            }
        }
        showcase.post(1796601600 + seed * 2400);
        if seed >= 28 && stage_captures.iter().all(|captured| *captured) {
            break;
        }
    }
    assert!(stage_captures.iter().all(|captured| *captured));
    view.page = Page::Stats;
    view.stats_tab = 1;
    canvas.draw(&showcase, &view, 0);
    save(&canvas, "stats.png");
    let mut icon = Canvas::new(512, 512);
    icon.art(true);
    save(&icon, "icon.png");
    let mut cover = Canvas::new(1280, 720);
    cover.art(false);
    save(&cover, "cover.png");
    Ok(())
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--capture") {
        capture(
            Path::new(args.get(2).map(String::as_str).unwrap_or("store")),
            args.get(3).map(Path::new),
        )?;
        return Ok(());
    }
    let path = location();
    fs::create_dir_all(path.parent().unwrap())?;
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("lock"))?;
    fs2::FileExt::try_lock_exclusive(&lock)?;
    let mut profile = Profile::load(&path)?;
    let mut view = lobby();
    if let Some(tour) = &profile.tour {
        view.squid = tour.squid;
    }
    if let Some(tour) = &profile.final_replay {
        view.page = Page::Table;
        view.show.shots = Broadcast::complete(tour);
        for event in tour.hand.as_ref().unwrap().all_ins.iter().rev() {
            view.show.shots.push_front(Shot::AllIn(*event));
        }
    }
    let mut input = Input::new(InputConfig::load());
    let mut previous = [false; 16];
    let mut canvas = Canvas::new(640, 480);
    let mut previous_time = Instant::now();
    let mut last_clock = 0;
    let mut dirty = true;
    unsafe {
        rl::SetConfigFlags(if cfg!(feature = "gizlet-os") { 2 } else { 4 });
        rl::InitWindow(640, 480, c"Summit Table | 巅峰牌桌".as_ptr());
        if !rl::IsWindowReady() {
            return Err("Window unavailable".into());
        }
        let sound = Audio::open();
        rl::SetExitKey(0);
        rl::SetTargetFPS(30);
        let image = rl::Image {
            data: canvas.pixels.data_mut().as_mut_ptr().cast(),
            width: 640,
            height: 480,
            mipmaps: 1,
            format: 7,
        };
        let texture = rl::LoadTextureFromImage(image);
        let smoke = args.iter().any(|arg| arg == "--smoke");
        let mut frames = 0;
        while !rl::WindowShouldClose() {
            let instant = Instant::now();
            let step = (instant - previous_time).as_secs_f32().min(0.12);
            previous_time = instant;
            let old_shot = view.show.shots.front().cloned();
            let old_page = view.page;
            let previous_events = profile
                .tour
                .as_ref()
                .and_then(|tour| tour.hand.as_ref())
                .map_or(0, |hand| hand.all_ins.len());
            let marker = profile.tour.as_ref().and_then(|tour| {
                tour.hand.as_ref().map(|hand| {
                    (
                        tour.number,
                        hand.done,
                        hand.street,
                        hand.actor,
                        hand.paid[hand.actor],
                    )
                })
            });
            let frame = input.read(rl::GetTime(), false);
            let mut running = true;
            let mut changed = false;
            for key in [
                Button::Up,
                Button::Down,
                Button::Left,
                Button::Right,
                Button::A,
                Button::B,
                Button::X,
                Button::Y,
            ] {
                let pressed = frame.active(key);
                if pressed && !previous[key as usize] {
                    running = turn(&mut view, &mut profile, key);
                    changed = true;
                }
                previous[key as usize] = pressed;
            }
            let mut cue = None;
            if view.page == Page::Table && view.show.shots.front().is_some() {
                if view.show.shots.front() == old_shot.as_ref() {
                    view.show.elapsed += step;
                    if !view.show.shots.front().unwrap().holds()
                        && view.show.elapsed >= view.show.shots.front().unwrap().length()
                    {
                        view.show.next();
                        if view.show.shots.is_empty() && profile.final_replay.is_some() {
                            profile.final_replay = None;
                            view.page = Page::Result;
                            changed = true;
                        }
                    }
                }
                dirty = true;
            } else if view.page == Page::Table && profile.tour.is_some() {
                let tour = profile.tour.as_mut().unwrap();
                let hand = tour.hand.as_ref().unwrap();
                let same_turn = marker.is_some_and(|(number, done, street, actor, _)| {
                    number == tour.number
                        && done == hand.done
                        && street == hand.street
                        && actor == hand.actor
                });
                if !hand.done && hand.ids[hand.actor] != 0 && same_turn && old_shot.is_none() {
                    view.show.think += step;
                    dirty = true;
                }
                if !hand.done
                    && hand.ids[hand.actor] != 0
                    && view.show.think >= view.show.budget
                    && same_turn
                    && old_shot.is_none()
                {
                    let action = hand.ai(&tour.chips, &mut tour.dice);
                    tour.play(action);
                    view.choice = 1;
                    changed = true;
                }
            }
            if changed {
                if let Some(tour) = profile.tour.as_ref() {
                    let hand = tour.hand.as_ref().unwrap();
                    if let Some((number, done, street, actor, paid)) = marker {
                        if number != tour.number {
                            view.show.reset_clock(tour);
                            view.show.bet = None;
                            cue = Some(Cue::Deal);
                        } else if !done
                            && (hand.done || street != hand.street || actor != hand.actor)
                        {
                            let added = hand.paid[actor] - paid;
                            if added > 0 {
                                view.show.bet = Some((actor, added, 0.));
                            }
                            cue = Some(match hand.last.map(|(_, action, _)| action) {
                                Some(Move::Raise(_)) => Cue::Raise,
                                _ if added > 0 => Cue::Chips,
                                Some(Move::Fold) => Cue::Deal,
                                _ => Cue::Check,
                            });
                            if street != hand.street && !hand.done {
                                cue = Some(Cue::Flip);
                            }
                            view.show.reset_clock(tour);
                        }
                    }
                    let newly_finished = hand.done
                        && marker
                            .is_none_or(|(number, done, _, _, _)| number != tour.number || !done);
                    if newly_finished {
                        view.show.shots = Broadcast::complete(tour);
                        view.show.elapsed = 0.;
                    }
                    if let Some((number, ..)) = marker {
                        let start = if tour.number != number {
                            0
                        } else {
                            previous_events
                        };
                        for event in hand.all_ins[start..].iter().rev() {
                            view.show.shots.push_front(Shot::AllIn(*event));
                            view.show.elapsed = 0.;
                        }
                    } else if newly_finished {
                        for event in hand.all_ins.iter().rev() {
                            view.show.shots.push_front(Shot::AllIn(*event));
                        }
                    }
                }
                if profile
                    .tour
                    .as_ref()
                    .is_some_and(|tour| tour.finish.is_some())
                {
                    profile.post(now());
                    view.page = Page::Table;
                    view.choice = 0;
                }
                profile.store(&path)?;
                dirty = true;
            }
            if view.page == Page::Table {
                if let Some((_, _, age)) = &mut view.show.bet {
                    if view.show.shots.is_empty() {
                        *age += step;
                    }
                    if *age > 0.64 || !view.show.shots.is_empty() {
                        view.show.bet = None;
                    }
                    dirty = true;
                }
                if old_shot.as_ref() != view.show.shots.front() {
                    if let Some(shot) = view.show.shots.front() {
                        cue = Some(Cue::for_shot(shot));
                    }
                }
                if old_page == Page::Lobby && view.show.shots.is_empty() {
                    cue = Some(Cue::Deal);
                }
            }
            if let Some(cue) = cue {
                sound.play(cue, profile.muted);
            }
            if view.page == Page::Confirm && old_page != Page::Confirm {
                sound.play(Cue::Check, profile.muted);
            }
            if !running {
                break;
            }
            let clock = now();
            if dirty || (view.page == Page::Lobby && profile.until > 0 && last_clock != clock) {
                canvas.draw(&profile, &view, clock);
                rl::UpdateTexture(texture, canvas.pixels.data().as_ptr().cast());
                dirty = false;
                last_clock = clock;
            }
            let width = rl::GetScreenWidth() as f32;
            let height = rl::GetScreenHeight() as f32;
            let scale = (width / 640.).min(height / 480.);
            let dest = rl::Rectangle {
                x: (width - 640. * scale) / 2.,
                y: (height - 480. * scale) / 2.,
                width: 640. * scale,
                height: 480. * scale,
            };
            rl::BeginDrawing();
            rl::ClearBackground(rl::Color {
                r: 8,
                g: 25,
                b: 32,
                a: 255,
            });
            rl::DrawTexturePro(
                texture,
                rl::Rectangle {
                    x: 0.,
                    y: 0.,
                    width: 640.,
                    height: 480.,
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
            if smoke && frames >= 3 {
                break;
            }
        }
        rl::UnloadTexture(texture);
        rl::CloseWindow();
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Summit Table: {error}");
        std::process::exit(1);
    }
}
