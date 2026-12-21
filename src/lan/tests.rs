use super::*;
use crate::screen::Screen;
use std::time::{Duration, Instant};

fn tap(a: &mut App, btn: Btn) {
    let control = a
        .controls()
        .into_iter()
        .find(|b| b.id == btn && b.enabled)
        .unwrap_or_else(|| panic!("control {btn:?} missing"));
    let (x, y) = (control.x + control.w / 2, control.y + control.h / 2);
    assert_eq!(a.target(x, y), Some(btn));
    a.click(x, y);
}
fn pump(peers: &mut [App], until: impl Fn(&[App]) -> bool) {
    let start = Instant::now();
    loop {
        for app in peers.iter_mut() {
            app.tick(1. / 30.);
            assert_eq!(app.page, Page::Room, "{}", app.notice);
        }
        if until(peers) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::yield_now();
    }
}
fn picture(screen: &mut Screen, app: &App, name: &str) {
    // Never write a live room code, a host lobby or a real interface address to disk.
    assert!(!matches!(app.page, Page::Create | Page::Code));
    assert!(app.address.is_empty() || app.address == "127.0.0.1");
    assert!(!app.is_host() || app.table().is_some());
    screen.multiplayer(app);
    if let Some(root) = std::env::var_os("SUMMIT_TEST_PICTURES") {
        let dir = std::path::PathBuf::from(root);
        std::fs::create_dir_all(&dir).unwrap();
        screen
            .art
            .buffer
            .save_png(dir.join(format!("{name}.png")))
            .unwrap();
    }
    assert!(
        screen
            .art
            .buffer
            .data()
            .chunks_exact(4)
            .filter(|p| p[0] > 185 && p[1] > 137)
            .count()
            > 1500
    );
}
#[test]
fn hotel_defaults_to_solo_and_returns_to_the_selected_menu() {
    let mut a = App::new(true);
    assert!(a.at_home() && !a.home_online());
    assert_eq!(a.focus, Btn::Solo);
    assert_eq!(
        a.controls()
            .iter()
            .filter(|c| c.id != Btn::Back)
            .map(|c| c.id)
            .collect::<Vec<_>>(),
        [Btn::Solo, Btn::Online]
    );
    a.key(Input::Ok);
    assert!(!a.active && !a.at_home() && !a.exit);
    a.return_home();
    assert!(a.at_home() && !a.home_online());
    a.key(Input::Up);
    assert!(a.home_online());
    a.key(Input::Ok);
    assert!(a.at_network_menu());
    assert_eq!(a.focus, Btn::Host);
    let alias = a.alias;
    tap(&mut a, Btn::Nick);
    assert_ne!(a.alias, alias);
    a.key(Input::Lower);
    assert_eq!(a.alias, alias);
    a.key(Input::Ok);
    assert_eq!(a.page, Page::Create);
    tap(&mut a, Btn::Refresh);
    a.key(Input::Back);
    assert!(a.at_network_menu());
    tap(&mut a, Btn::Back);
    assert!(a.home_online());
    a.key(Input::Left);
    assert_eq!(a.focus, Btn::Solo);
    a.key(Input::Back);
    assert!(a.exit && a.link.is_none());
}
#[test]
fn another_window_can_play_online_without_the_solo_save_lock() {
    let mut a = App::new(false);
    tap(&mut a, Btn::Solo);
    assert!(a.at_home() && a.remaining > 0. && !a.exit);
    tap(&mut a, Btn::Online);
    assert!(a.at_network_menu());
    assert_eq!(a.remaining, 0.);
}
#[test]
fn entry_rejects_invalid_ips_and_supports_controller_input() {
    let mut a = App::new(true);
    a.key(Input::Down);
    a.key(Input::Ok);
    assert!(a.at_network_menu());
    a.key(Input::Down);
    a.key(Input::Ok);
    assert_eq!(a.page, Page::Address);
    for c in "203.0.113.1".chars() {
        a.typed(c);
    }
    a.key(Input::Book);
    assert_eq!(a.page, Page::Address);
    a.key(Input::Boost);
    a.key(Input::Ok);
    tap(&mut a, Btn::Digit('.'));
    a.key(Input::Ok);
    a.key(Input::Book);
    assert_eq!(a.page, Page::Code);
    assert_eq!(a.address, "10.199.1.1");
    a.key(Input::Right);
    a.key(Input::Down);
    a.key(Input::Down);
    assert_eq!(a.focus, Btn::Digit('8'));
    a.key(Input::Down);
    assert_eq!(a.focus, Btn::Digit('0'));
    a.key(Input::Right);
    assert_eq!(a.focus, Btn::Delete);
    a.key(Input::Up);
    assert_eq!(a.focus, Btn::Digit('9'));
    a.key(Input::Lower);
    a.key(Input::Book);
    assert_eq!(a.page, Page::Code);
    a.key(Input::Back);
    assert_eq!(a.page, Page::Address);
    a.key(Input::Back);
    assert!(a.at_network_menu());
    assert_eq!(a.focus, Btn::Join);
    a.key(Input::Back);
    assert!(a.home_online());
    tap(&mut a, Btn::Solo);
    assert!(!a.active);
}
#[test]
fn application_lobby_nine_views_bets_and_all_in_confirmation() {
    let mut screen = Screen::new();
    let mut host = App::new(true);
    host.alias = 0;
    picture(&mut screen, &host, "home");
    host.key(Input::Down);
    picture(&mut screen, &host, "home-online");
    tap(&mut host, Btn::Online);
    picture(&mut screen, &host, "network");
    tap(&mut host, Btn::Host);
    host.key(Input::Left);
    assert_eq!(host.addresses[host.index], Ipv4Addr::LOCALHOST);
    host.key(Input::Ok);
    assert!(host.is_host(), "{}", host.notice);
    assert!(!host
        .controls()
        .iter()
        .any(|b| b.id == Btn::Start && b.enabled));
    let code = host.link.as_ref().unwrap().code().unwrap().to_owned();
    let mut peers = vec![host];
    for i in 1..9 {
        let mut guest = App::new(false);
        guest.alias = i as u8;
        tap(&mut guest, Btn::Online);
        tap(&mut guest, Btn::Join);
        if i == 1 {
            picture(&mut screen, &guest, "join");
        }
        for c in "127.0.0.1".chars() {
            guest.typed(c);
        }
        guest.key(Input::Ok);
        assert_eq!(guest.page, Page::Code);
        for c in code.chars() {
            guest.typed(c);
        }
        guest.key(Input::Ok);
        peers.push(guest);
        pump(&mut peers, |p| {
            p.iter()
                .all(|a| a.snap.as_ref().is_some_and(|s| s.aliases.len() == i + 1))
        });
    }
    picture(&mut screen, &peers[1], "lobby-guest");
    tap(&mut peers[0], Btn::Start);
    pump(&mut peers, |p| p.iter().all(|a| a.table().is_some()));
    let actor = peers[0].table().unwrap().actor.unwrap();
    for (i, a) in peers.iter().enumerate() {
        assert_eq!(a.my_turn(), actor == i);
        assert_eq!(a.hit(640, 880), actor == i);
        assert_eq!(a.target(1015, 44), Some(Btn::Log));
        assert_eq!(a.target(1188, 44), Some(Btn::Leave));
        assert!(a.prior().is_none());
        let (s, t, now, _) = a.scene().unwrap();
        assert_eq!((s.you, t.number, now), (i, 1, a.clock()));
    }
    let app = &mut peers[actor];
    picture(&mut screen, app, "deal");
    tap(app, Btn::Raise);
    assert!(app.editing_amount() && app.scene().is_some());
    app.key(Input::Back);
    app.tick(1.5);
    picture(&mut screen, app, "nine");
    tap(app, Btn::Raise);
    tap(app, Btn::Max);
    tap(app, Btn::Bet);
    assert!(matches!(app.overlay, Overlay::AllIn(_)));
    assert_eq!(app.focus, Btn::Stay);
    assert!(app.scene().is_some());
    picture(&mut screen, app, "all-in");
    app.key(Input::Ok);
    assert!(app.editing_amount());
    assert_eq!(app.table().unwrap().turn, 1);
    assert!(!app.pending);
    tap(app, Btn::Min);
    app.key(Input::Right);
    assert_eq!(app.amount, 2500);
    picture(&mut screen, app, "raise");
    tap(app, Btn::Bet);
    pump(&mut peers, |p| {
        p.iter().all(|a| a.table().unwrap().turn == 2)
    });
    for (i, a) in peers.iter_mut().enumerate() {
        a.tick(0.25);
        let prior = a.prior().unwrap();
        assert_eq!((prior.number, prior.turn), (1, 1));
        assert!(prior
            .players
            .iter()
            .enumerate()
            .all(|(j, p)| p.hole.is_some() == (i == j)));
    }
    for _ in 0..40 {
        let t = peers[0].table().unwrap();
        if t.done {
            break;
        }
        let turn = t.turn;
        let actor = t.actor.unwrap();
        let len = t.board.len();
        let app = &mut peers[actor];
        assert_eq!(app.focus, Btn::Call);
        if len == 3 && app.prior().unwrap().board.is_empty() {
            app.tick(1.5);
            picture(&mut screen, app, "flop");
        }
        app.key(Input::Ok);
        pump(&mut peers, |p| {
            p.iter().all(|a| a.table().unwrap().turn > turn)
        });
    }
    assert!(peers[0].table().unwrap().showdown);
    peers[0].tick(1.5);
    picture(&mut screen, &peers[0], "showdown");
    tap(&mut peers[0], Btn::Log);
    assert!(peers[0].scene().is_some());
    picture(&mut screen, &peers[0], "log");
    peers[0].key(Input::Back);
    tap(&mut peers[0], Btn::Deal);
    pump(&mut peers, |p| {
        p.iter().all(|a| a.table().unwrap().number == 2)
    });
    assert!(peers.iter().all(|a| a.prior().is_none()));
    picture(&mut screen, &peers[0], "next-hand");
    tap(&mut peers[0], Btn::Leave);
    assert!(peers[0].scene().is_some());
    tap(&mut peers[0], Btn::Stay);
    assert_eq!(peers[0].table().unwrap().number, 2);
    tap(&mut peers[0], Btn::Leave);
    tap(&mut peers[0], Btn::Quit);
    assert!(peers[0].at_network_menu());
    for peer in peers.iter_mut().skip(1) {
        peer.tick(0.1);
        assert!(peer.at_network_menu());
        assert!(peer.scene().is_none() && peer.prior().is_none());
    }
}
