use super::*;
use crate::duel::Career;
use crate::lan::net::Snapshot;
use crate::lan::table::{Player, Table, View};

fn room(you: usize, count: usize) -> Snapshot {
    Snapshot {
        you,
        aliases: (0..count as u8).collect(),
        online: vec![true; count],
        table: None,
        seconds: 39,
    }
}
#[test]
fn chairs_rotate_without_revealing_a_different_seat() {
    for count in 2..=9 {
        let table = Table::new(count).unwrap();
        for me in 0..count {
            let r = room(me, count);
            let view = table.view(me);
            let f = TableFrame::network(&r, &view, None, 1.).unwrap();
            assert_eq!(f.seats.len(), count);
            assert_eq!(f.seats[0].slot, 0);
            assert_eq!(f.seats[0].cards, view.players[me].hole);
            assert_eq!(f.seats[f.dealer].name, r.name(view.button));
            let mut seen = [false; 9];
            for (offset, seat) in f.seats.iter().enumerate() {
                assert!(!seen[seat.slot]);
                seen[seat.slot] = true;
                assert_eq!(seat.cards.is_some(), offset == 0);
                let id = (offset + me) % count;
                assert_eq!(seat.name, r.name(id));
                assert_eq!(seat.chips, view.players[id].chips);
                assert_eq!(seat.timer.is_some(), view.actor == Some(id));
            }
            assert!(f.five.is_none() && f.board.is_empty());
        }
    }
}
#[test]
fn observers_see_no_own_cards_or_wrong_reveals() {
    let r = room(1, 5);
    let mut t = Table::new(5).unwrap().view(1);
    t.players[1].in_hand = false;
    t.players[1].live = false;
    t.button = 3;
    t.players[4].hole = Some([0, 1]); // Even a malformed face-down view should not be rendered face up.
    let f = TableFrame::network(&r, &t, None, 0.5).unwrap();
    assert_eq!(f.seats[f.dealer].name, r.name(3));
    assert!(f.seats.iter().all(|s| s.slot != 0 && s.cards.is_none()));
    let mut screen = Screen::new();
    screen.draw_arena(&f);
    t.players[4].live = false;
    t.done = true;
    t.showdown = true;
    t.actor = None;
    let f = TableFrame::network(&r, &t, None, 0.5).unwrap();
    assert!(f.seats.iter().all(|s| s.cards.is_none()));
}
#[test]
fn arena_is_identical_for_the_same_deal_in_either_mode() {
    let mut state = Session::new(Career::default());
    state.enter(Mode::Final, 23);
    state.key(Input::Ok);
    let h = &state.game().hand;
    let local = TableFrame::solo(&state);
    let room = room(0, 9);
    let wire = View {
        number: local.number,
        turn: 5,
        button: local.dealer,
        board: local.board.to_vec(),
        bb: local.bb,
        ante: local.ante,
        pot: local.pot,
        actor: Some(0),
        due: h.due(),
        min_raise: None,
        max_raise: 0,
        done: false,
        showdown: false,
        champion: None,
        log: vec![],
        players: local
            .seats
            .iter()
            .enumerate()
            .map(|(index, s)| Player {
                chips: s.chips,
                bet: h.bets[index],
                live: s.live,
                in_hand: true,
                hole: s.cards,
                award: 0,
                net: 0,
                note: String::new(),
            })
            .collect(),
    };
    let remote = TableFrame::network(&room, &wire, None, 2.).unwrap();
    let mut screen = Screen::new();
    screen.draw_arena(&local);
    let original = screen.art.buffer.data().to_vec();
    screen.art.buffer.fill(tiny_skia::Color::BLACK);
    screen.draw_arena(&remote);
    // Compare unmasked pixels in the character, community-card, chip and hand regions.
    for (x, y, w, height) in [
        (5, 90, 1270, 144),
        (332, 393, 616, 186),
        (120, 645, 265, 137),
        (430, 610, 396, 150),
    ] {
        for line in y..y + height {
            let i = 4 * (line * 1280 + x);
            assert!(
                original[i..i + w * 4] == screen.art.buffer.data()[i..i + w * 4],
                "scene mismatch at {x}, {line}"
            );
        }
    }
}
#[test]
fn network_transitions_animate_without_extending_a_turn() {
    let mut tab = Table::new(2).unwrap();
    let r = room(0, 2);
    let v = tab.view(0);
    let f = TableFrame::network(&r, &v, None, 0.15).unwrap();
    assert!(f.deal.is_some());
    let actor = v.actor.unwrap();
    tab.act(actor, v.turn, Move::Call).unwrap();
    let p = tab.view(0);
    let push = TableFrame::network(&r, &p, Some(&v), 0.1).unwrap();
    assert_eq!(push.push.unwrap().1, 600);
    tab.act(p.actor.unwrap(), p.turn, Move::Call).unwrap();
    let flop = tab.view(0);
    let early = TableFrame::network(&r, &flop, Some(&p), 0.1).unwrap();
    let late = TableFrame::network(&r, &flop, Some(&p), 1.).unwrap();
    assert!(early.progress[0] > 0. && early.progress[0] < 1.);
    assert_eq!(early.progress[2], 0.);
    assert_eq!(late.progress[2], 1.);
    let mut current = flop;
    while !current.done {
        tab.act(current.actor.unwrap(), current.turn, Move::Call)
            .unwrap();
        current = tab.view(0);
    }
    let end = TableFrame::network(&r, &current, None, 0.75).unwrap();
    assert!(end.reveal.is_some() && end.collect.is_some() && end.five.is_some());
}

#[test]
fn heads_up_keeps_the_same_seated_harbor_view() {
    let mut state = Session::new(Career::default());
    state.enter(Mode::Duel, 8);
    let frame = TableFrame::solo(&state);
    assert_eq!(
        frame.seats.iter().map(|s| s.slot).collect::<Vec<_>>(),
        [0, 4]
    );
    assert_eq!(frame.seats[1].name, "Vega");
    assert_eq!(frame.seats[1].cards, None);
    let mut screen = Screen::new();
    screen.draw(&state);
    let mut expected = Screen::new();
    expected.draw_arena(&frame);
    assert!(
        screen.art.buffer.data()[..1280 * 4 * 760] == expected.art.buffer.data()[..1280 * 4 * 760]
    );
    let guest = room(0, 2);
    let table = Table::new(2).unwrap().view(0);
    let seat = TableFrame::network(&guest, &table, None, 0.).unwrap();
    assert_eq!(seat.seats[1].slot, frame.seats[1].slot);
    let mut live = Screen::new();
    live.draw_arena(&seat);
    assert!(
        live.art.buffer.data()[1280 * 4 * 90..1280 * 4 * 228]
            == screen.art.buffer.data()[1280 * 4 * 90..1280 * 4 * 228]
    );
}

#[test]
fn scaled_handheld_canvases_render_harbor_and_lan_cleanly() {
    let mut solo = Session::new(Career::default());
    solo.enter(Mode::Final, 23);
    solo.key(Input::Ok);
    let app = crate::lan::App::new(true);
    for (scale, expected) in [(0.5f32, (640u32, 480u32)), (0.75f32, (960u32, 720u32))] {
        let mut screen = Screen::with_scale(scale);
        assert_eq!(
            (screen.art.pixel_width(), screen.art.pixel_height()),
            expected
        );
        screen.multiplayer(&app);
        assert!(
            screen
                .art
                .buffer
                .data()
                .chunks_exact(4)
                .filter(|p| p[0] > 180 && p[1] > 130)
                .count()
                > 300
        );
        screen.draw(&solo);
        // Verify rich Harbor red felt pixels are present at scaled resolution.
        assert!(
            screen
                .art
                .buffer
                .data()
                .chunks_exact(4)
                .filter(|p| p[0] > 90 && p[1] < 35 && p[2] < 45)
                .count()
                > 10_000
        );
    }
}

#[test]
fn render_key_skips_idle_table_frames_and_tracks_changes() {
    let mut harbor = crate::harbor::Harbor::new(Some(Career::default()));
    harbor.key(Input::Ok); // Enter solo hotel
    harbor.solo.enter(Mode::Final, 23);
    while harbor.solo.beat != Beat::Choice {
        harbor.solo.advance();
    }
    let idle_a = harbor.render_key();
    harbor.tick(0.5, true);
    let idle_b = harbor.render_key();
    assert_eq!(idle_a, idle_b, "idle Choice frame must not trigger redundant redraws");

    harbor.key(Input::Right);
    let moved = harbor.render_key();
    assert_ne!(idle_b, moved, "changing selection must invalidate render key");

    harbor.key(Input::Sound);
    let muted = harbor.render_key();
    assert_ne!(moved, muted, "mute toast must invalidate render key");
    harbor.tick(1.5, true);
    let expired = harbor.render_key();
    assert_ne!(muted, expired, "toast expiry must invalidate render key");
}

#[test]
#[ignore]
fn perf_render_benchmark() {
    use std::time::Instant;

    for (label_res, scale) in [("1280x960", 1.0f32), ("960x720", 0.75f32), ("640x480", 0.5f32)] {
        println!("\n==================== {label_res} (scale={scale}) ====================");
        let mut cold = Vec::new();
        for _ in 0..3 {
            let t0 = Instant::now();
            let _s = Screen::with_scale(scale);
            cold.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        println!(
            "COLD Screen::with_scale({scale}) ms: [{:.2}, {:.2}, {:.2}]",
            cold[0], cold[1], cold[2]
        );

        let mut screen = Screen::with_scale(scale);
        fn bench(label: &str, frames: usize, mut f: impl FnMut(usize)) {
            f(0);
            let mut results = Vec::new();
            for _ in 0..3 {
                let t0 = Instant::now();
                for i in 0..frames {
                    f(i);
                }
                results.push(t0.elapsed().as_secs_f64() * 1000.0 / frames as f64);
            }
            println!(
                "SCENARIO {label:<28} ms/frame (3 trials): [{:.3}, {:.3}, {:.3}]",
                results[0], results[1], results[2]
            );
        }

        let mut app = crate::lan::App::new(true);
        bench("hotel_home", 60, |_| {
            app.tick(1.0 / 30.0);
            screen.multiplayer(&app);
        });

        let mut harbor = Session::new(Career::default());
        bench("solo_harbor", 60, |_| {
            harbor.tick(1.0 / 30.0);
            screen.draw(&harbor);
        });

        let mut final_flop = Session::new(Career::default());
        final_flop.enter(Mode::Final, 23);
        while !(final_flop.beat == Beat::Choice && final_flop.visible >= 3) {
            if final_flop.beat == Beat::Choice {
                final_flop.auto_action(Move::Call);
            } else {
                final_flop.advance();
            }
            if final_flop.beat == Beat::Result {
                final_flop.key(Input::Ok);
            }
        }
        bench("final_9_flop_choice", 60, |_| {
            final_flop.time += 1.0 / 30.0;
            screen.draw(&final_flop);
        });

        let mut final_deal = Session::new(Career::default());
        final_deal.enter(Mode::Final, 23);
        bench("final_9_deal_anim", 60, |i| {
            final_deal.time = i as f32 / 30.0;
            final_deal.age = (i as f32 / 30.0) % 1.2;
            screen.draw(&final_deal);
        });

        let mut final_show = Session::new(Career::default());
        final_show.enter(Mode::Final, 18);
        {
            let game = final_show.career.finals.as_mut().unwrap();
            while !game.hand.done {
                assert!(game.hand.play(Move::Call, &mut game.chips));
            }
        }
        final_show.enter(Mode::Final, 18);
        assert_eq!(final_show.beat, Beat::Result);
        bench("final_9_showdown", 60, |_| {
            final_show.time += 1.0 / 30.0;
            screen.draw(&final_show);
        });

        let mut duel = Session::new(Career::default());
        duel.enter(Mode::Duel, 8);
        while duel.beat != Beat::Choice {
            if duel.beat == Beat::Result {
                duel.key(Input::Ok);
            } else {
                duel.advance();
            }
        }
        bench("duel_2_choice", 60, |_| {
            duel.time += 1.0 / 30.0;
            screen.draw(&duel);
        });
    }
}
