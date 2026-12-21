use super::*;
use std::net::Shutdown;

fn here(ip: Ipv4Addr) -> Host {
    Host::bind(SocketAddrV4::new(ip, 0), 0).unwrap()
}
fn invite(h: &Host, alias: u8) -> Guest {
    let std::net::SocketAddr::V4(addr) = h.listener.local_addr().unwrap() else {
        unreachable!()
    };
    Guest::new(addr, h.code.clone(), alias).unwrap()
}
fn until(mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "TCP event deadline"
        );
        std::thread::yield_now();
    }
}
fn connect(h: &mut Host, alias: u8) -> Guest {
    let mut g = invite(h, alias);
    until(|| {
        h.tick().unwrap();
        g.tick().unwrap();
        g.snapshot.is_some()
    });
    g
}
fn refusal(h: &mut Host, mut g: Guest) -> String {
    let mut error = None;
    until(|| {
        h.tick().unwrap();
        error = g.tick().err();
        error.is_some()
    });
    assert!(g.snapshot.is_none());
    error.unwrap()
}
fn sync(h: &mut Host, gs: &mut [Guest]) {
    let turn = h.snapshot(0).table.map(|t| t.turn);
    until(|| {
        h.tick().unwrap();
        for g in gs.iter_mut() {
            assert!(g.tick().unwrap().is_none());
        }
        gs.iter().all(|g| {
            g.snapshot.as_ref().is_some_and(|s| {
                s.table.as_ref().map(|t| t.turn) == turn && s.aliases.len() == h.seats.len()
            })
        })
    });
}
fn action(h: &mut Host, gs: &mut [Guest], action: Move) {
    let v = h.snapshot(0).table.unwrap();
    let actor = v.actor.unwrap();
    if actor == 0 {
        h.apply(0, Intent::Play(v.turn, action)).unwrap();
    } else {
        let g = &mut gs[actor - 1];
        assert_eq!(g.snapshot.as_ref().unwrap().you, actor);
        g.wire
            .as_mut()
            .unwrap()
            .send(&Request::Play {
                turn: v.turn,
                action,
            })
            .unwrap();
    }
    until(|| {
        h.tick().unwrap();
        h.snapshot(0).table.unwrap().turn == v.turn + 1
    });
    sync(h, gs);
}
fn compare(h: &Host, gs: &[Guest]) {
    let host = h.snapshot(0).table.unwrap();
    for (i, g) in gs.iter().enumerate() {
        let view = g.snapshot.as_ref().unwrap();
        assert_eq!(view.you, i + 1);
        let t = view.table.as_ref().unwrap();
        assert_eq!(
            (t.number, t.actor, t.pot, &t.board, t.done, t.champion),
            (
                host.number,
                host.actor,
                host.pot,
                &host.board,
                host.done,
                host.champion
            )
        );
        for (id, p) in t.players.iter().enumerate() {
            assert_eq!(p.chips, host.players[id].chips);
            assert_eq!(
                p.hole.is_some(),
                p.in_hand && (id == view.you || t.showdown && p.live)
            );
        }
        let public = serde_json::to_value(view).unwrap();
        for key in ["hand", "dice", "deck", "seed", "code", "identity"] {
            assert!(!public.to_string().contains(&format!("\"{key}\":")));
        }
    }
}
#[test]
fn nine_network_seats_and_tenth_rejected_then_showdown() {
    let mut h = here(Ipv4Addr::LOCALHOST);
    assert!(h.apply(0, Intent::Start).is_err());
    let mut gs: Vec<_> = (1..=8).map(|id| connect(&mut h, id)).collect();
    sync(&mut h, &mut gs);
    let extra = invite(&h, 10);
    assert!(refusal(&mut h, extra).contains("已满"));
    assert_eq!(h.seats.len(), 9);
    assert_eq!(h.peers.len(), 8);
    h.apply(0, Intent::Start).unwrap();
    sync(&mut h, &mut gs);
    let mut seen = vec![];
    loop {
        compare(&h, &gs);
        let v = h.snapshot(0).table.unwrap();
        if seen.last() != Some(&v.board.len()) {
            seen.push(v.board.len());
        }
        if v.done {
            assert!(v.showdown);
            assert_eq!(v.players.iter().map(|p| p.chips).sum::<i32>(), 540000);
            break;
        }
        let play = if v.turn == 1 {
            Move::Raise(v.min_raise.unwrap())
        } else if v.turn == 2 {
            Move::Fold
        } else {
            Move::Call
        };
        action(&mut h, &mut gs, play);
    }
    assert_eq!(seen, [0, 3, 4, 5]);
    let v = h.snapshot(0).table.unwrap();
    h.apply(0, Intent::Next(v.turn)).unwrap();
    sync(&mut h, &mut gs);
    compare(&h, &gs);
    assert_eq!(h.snapshot(0).table.unwrap().number, 2);
}
#[test]
fn bad_code_before_join_and_mid_match_join_are_rejected() {
    let mut h = here(Ipv4Addr::LOCALHOST);
    let mut bad = invite(&h, 1);
    if let Request::Join { code, .. } = &mut bad.hello {
        code.pop();
    }
    assert!(refusal(&mut h, bad).contains("房间码"));
    assert_eq!(h.seats.len(), 1);
    let mut gs = [connect(&mut h, 1)];
    h.apply(0, Intent::Start).unwrap();
    sync(&mut h, &mut gs);
    let stranger = invite(&h, 1);
    assert!(refusal(&mut h, stranger).contains("开赛"));
    assert!(h.apply(1, Intent::Start).is_err());
    assert_eq!(h.seats.len(), 2);
}
#[test]
fn disconnect_before_deal_releases_seat() {
    let mut h = here(Ipv4Addr::LOCALHOST);
    let a = connect(&mut h, 1);
    let mut b = connect(&mut h, 2);
    drop(a);
    until(|| {
        h.tick().unwrap();
        b.tick().unwrap();
        b.snapshot.as_ref().unwrap().you == 1
    });
    assert_eq!(h.snapshot(0).aliases, vec![0, 2]);
    assert_eq!(h.seats.len(), 2);
}
#[test]
fn stale_action_denied_then_disconnect_restores_same_private_hand() {
    let mut h = here(Ipv4Addr::LOCALHOST);
    let mut gs = [connect(&mut h, 3), connect(&mut h, 3)];
    h.apply(0, Intent::Start).unwrap();
    sync(&mut h, &mut gs);
    let initial = h.snapshot(0).table.unwrap();
    let g = &mut gs[0];
    let own = g.snapshot.as_ref().unwrap().table.as_ref().unwrap().players[1].hole;
    g.wire
        .as_mut()
        .unwrap()
        .send(&Request::Play {
            turn: initial.turn + 1,
            action: Move::Call,
        })
        .unwrap();
    until(|| {
        h.tick().unwrap();
        g.tick().unwrap().is_some()
    });
    assert_eq!(h.snapshot(0).table.unwrap().turn, initial.turn);
    g.wire
        .as_ref()
        .unwrap()
        .socket
        .shutdown(Shutdown::Both)
        .unwrap();
    until(|| {
        h.tick().unwrap();
        g.tick().unwrap();
        g.lost.is_some() && !h.snapshot(0).online[1]
    });
    g.retry = Instant::now();
    until(|| {
        h.tick().unwrap();
        g.tick().unwrap();
        g.lost.is_none() && h.snapshot(0).online[1]
    });
    assert_eq!(
        g.snapshot.as_ref().unwrap().table.as_ref().unwrap().players[1].hole,
        own
    );
    assert_eq!(h.seats.len(), 3);
    compare(&h, &gs);
}
#[test]
fn timeout_folds_a_bet_but_checks_when_free() {
    let mut h = here(Ipv4Addr::LOCALHOST);
    let mut gs = [connect(&mut h, 3)];
    h.apply(0, Intent::Start).unwrap();
    sync(&mut h, &mut gs);
    let actor = h.snapshot(0).table.unwrap().actor.unwrap();
    h.since = Instant::now() - Duration::from_secs(46);
    h.tick().unwrap();
    let v = h.snapshot(0).table.unwrap();
    assert!(v.done && !v.players[actor].live && !v.showdown);
    h.apply(0, Intent::Next(v.turn)).unwrap();
    sync(&mut h, &mut gs);
    action(&mut h, &mut gs, Move::Call);
    let v = h.snapshot(0).table.unwrap();
    assert_eq!(v.due, 0);
    h.since = Instant::now() - Duration::from_secs(46);
    h.tick().unwrap();
    let v = h.snapshot(0).table.unwrap();
    assert_eq!(v.board.len(), 3);
    assert!(v.players.iter().all(|p| p.live));
}
#[test]
fn disconnect_does_not_transfer_ownership_and_heads_up_can_finish() {
    let mut h = here(Ipv4Addr::LOCALHOST);
    let mut gs = [connect(&mut h, 1)];
    h.apply(0, Intent::Start).unwrap();
    sync(&mut h, &mut gs);
    for _ in 0..120 {
        let t = h.snapshot(0).table.unwrap();
        if t.champion.is_some() {
            break;
        }
        if t.done {
            h.apply(0, Intent::Next(t.turn)).unwrap();
            sync(&mut h, &mut gs);
        } else {
            action(
                &mut h,
                &mut gs,
                if t.min_raise.is_some() {
                    Move::Raise(t.max_raise)
                } else {
                    Move::Call
                },
            );
        }
        compare(&h, &gs);
    }
    assert!(h.snapshot(0).table.unwrap().champion.is_some());
    assert!(h.apply(1, Intent::Lobby).is_err());
    h.apply(0, Intent::Lobby).unwrap();
    sync(&mut h, &mut gs);
    assert!(gs[0].snapshot.as_ref().unwrap().table.is_none());
    h.apply(0, Intent::Start).unwrap();
    sync(&mut h, &mut gs);
    compare(&h, &gs);
}
#[test]
fn selects_virtual_subnets_but_not_usb_or_public_ips() {
    for n in 1..=255 {
        for end in [1, 2, 254] {
            let ip = Ipv4Addr::new(10, 199, n, end);
            assert!(allowed(ip) && gizlet(ip));
        }
    }
    assert!(!gizlet(Ipv4Addr::new(10, 199, 0, 2)));
    assert!(!allowed(Ipv4Addr::UNSPECIFIED));
    assert!(!allowed(Ipv4Addr::new(203, 0, 113, 9)));
    assert!(allowed(Ipv4Addr::new(192, 168, 1, 9)));
}
#[test]
#[ignore = "explicit local adapter test; binds only to this computer, no discovery or scanning"]
fn local_interfaces() {
    let interfaces=addresses();println!("Gizlet interfaces: {}",interfaces.iter().filter(|ip|gizlet(**ip)).count());
    for ip in interfaces {
        if ip.is_loopback() || ip.is_link_local() {
            continue;
        }
        println!("Local adapter type: {}", if gizlet(ip){"Gizlet"}else if ip.is_private(){"private"}else{"CGNAT"});
        let mut h = here(ip);
        let mut gs = [connect(&mut h, 2)];
        h.apply(0, Intent::Start).unwrap();
        sync(&mut h, &mut gs);
        action(&mut h, &mut gs, Move::Call);
        compare(&h, &gs);
        println!(
            "local interface exchange OK: {}",
            if gizlet(ip) {
                "Gizlet LAN"
            } else {
                "private IPv4"
            }
        );
    }
}
