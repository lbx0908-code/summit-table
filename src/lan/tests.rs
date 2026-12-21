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
fn entry_rejects_invalid_ips_and_supports_controller_input() {
    let mut a = App::new(true);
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
    a.key(Input::Lower);
    a.key(Input::Book);
    assert_eq!(a.page, Page::Code);
    a.key(Input::Back);
    assert_eq!(a.page, Page::Address);
    a.key(Input::Back);
    tap(&mut a, Btn::Solo);
    assert!(!a.active);
}
#[test]
fn application_lobby_nine_views_bets_and_all_in_confirmation() {
    let mut screen = Screen::new();
    let mut host = App::new(true);
    host.alias = 0;
    picture(&mut screen, &host, "home");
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
    }
    let app = &mut peers[actor];
    app.tick(0.5);
    picture(&mut screen, app, "nine");
    tap(app, Btn::Raise);
    tap(app, Btn::Max);
    tap(app, Btn::Bet);
    assert!(matches!(app.overlay, Overlay::AllIn(_)));
    assert_eq!(app.focus, Btn::Stay);
    app.key(Input::Ok);
    assert!(app.editing_amount());
    tap(app, Btn::Min);
    app.key(Input::Right);
    assert_eq!(app.amount, 2500);
    picture(&mut screen, app, "raise");
    tap(app, Btn::Bet);
    pump(&mut peers, |p| {
        p.iter().all(|a| a.table().unwrap().turn == 2)
    });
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
        if len == 3 {
            app.tick(0.5);
            picture(&mut screen, app, "flop");
        }
        app.key(Input::Ok);
        pump(&mut peers, |p| {
            p.iter().all(|a| a.table().unwrap().turn > turn)
        });
    }
    assert!(peers[0].table().unwrap().showdown);
    picture(&mut screen, &peers[0], "showdown");
    tap(&mut peers[0], Btn::Log);
    picture(&mut screen, &peers[0], "log");
    peers[0].key(Input::Back);
    tap(&mut peers[0], Btn::Deal);
    pump(&mut peers, |p| {
        p.iter().all(|a| a.table().unwrap().number == 2)
    });
    tap(&mut peers[0], Btn::Leave);
    tap(&mut peers[0], Btn::Quit);
    assert_eq!(peers[0].page, Page::Home);
    for peer in peers.iter_mut().skip(1) {
        peer.tick(0.1);
        assert_eq!(peer.page, Page::Home);
    }
}

#[test]
fn classic_menu_routes_to_original_profile() {
    let mut app = App::new(true);
    tap(&mut app, Btn::Classic);
    assert!(app.exit && app.classic && app.link.is_none());
    assert!(crate::classic::profile_path_for_test().ends_with("profile.json"));
    assert_ne!(
        crate::classic::profile_path_for_test(),
        crate::duel::location("SummitTable-LAN-21")
    );
}
