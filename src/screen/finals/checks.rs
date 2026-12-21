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
            let f = TableFrame::network(&r, &view, None, 0., 1.).unwrap();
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
    let f = TableFrame::network(&r, &t, None, 3., 0.5).unwrap();
    assert_eq!(f.seats[f.dealer].name, r.name(3));
    assert!(f.seats.iter().all(|s| s.slot != 0 && s.cards.is_none()));
    let mut screen = Screen::new();
    screen.draw_arena(&f);
    t.players[4].live = false;
    t.done = true;
    t.showdown = true;
    t.actor = None;
    let f = TableFrame::network(&r, &t, None, 3., 0.5).unwrap();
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
    let remote = TableFrame::network(&room, &wire, None, local.time, 2.).unwrap();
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
    let f = TableFrame::network(&r, &v, None, 0., 0.15).unwrap();
    assert!(f.deal.is_some());
    let actor = v.actor.unwrap();
    tab.act(actor, v.turn, Move::Call).unwrap();
    let p = tab.view(0);
    let push = TableFrame::network(&r, &p, Some(&v), 0., 0.1).unwrap();
    assert_eq!(push.push.unwrap().1, 600);
    tab.act(p.actor.unwrap(), p.turn, Move::Call).unwrap();
    let flop = tab.view(0);
    let early = TableFrame::network(&r, &flop, Some(&p), 1., 0.1).unwrap();
    let late = TableFrame::network(&r, &flop, Some(&p), 2., 1.).unwrap();
    assert!(early.progress[0] > 0. && early.progress[0] < 1.);
    assert_eq!(early.progress[2], 0.);
    assert_eq!(late.progress[2], 1.);
    let mut current = flop;
    while !current.done {
        tab.act(current.actor.unwrap(), current.turn, Move::Call)
            .unwrap();
        current = tab.view(0);
    }
    let end = TableFrame::network(&r, &current, None, 5., 0.75).unwrap();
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
    let seat = TableFrame::network(&guest, &table, None, 0., 0.).unwrap();
    assert_eq!(seat.seats[1].slot, frame.seats[1].slot);
    let mut live = Screen::new();
    live.draw_arena(&seat);
    assert!(
        live.art.buffer.data()[1280 * 4 * 90..1280 * 4 * 228]
            == screen.art.buffer.data()[1280 * 4 * 90..1280 * 4 * 228]
    );
}
