use super::*;
use poker::{rank, Dice, Hand, Tour, FIELD, STACK};
#[test]
fn showdown_only_reveals_live_hands_and_runs_out_in_order() {
    let mut tour = Tour::new(false, 92);
    let hand = tour.hand.as_mut().unwrap();
    hand.live.fill(false);
    hand.live[0] = true;
    hand.live[2] = true;
    hand.done = true;
    hand.showdown = true;
    hand.street = 1;
    hand.main_winners = vec![0];
    hand.won[0] = 1800;
    let shots: Vec<_> = Broadcast::complete(&tour).into_iter().collect();
    assert_eq!(
        &shots[..3],
        &[Shot::Runout(2), Shot::Runout(3), Shot::Recap]
    );
    let hand = tour.hand.as_mut().unwrap();
    hand.showdown = false;
    assert!(!Broadcast::complete(&tour)
        .iter()
        .any(|shot| matches!(shot, Shot::Reveal(_) | Shot::Runout(_) | Shot::Compare(_))));
}
#[test]
fn best_five_reproduces_score_with_kicker() {
    let hand = &mut Tour::new(false, 51).hand.unwrap();
    hand.board = ["Ac", "Ad", "7h", "Ts", "2h"].map(card);
    hand.hole[0] = ["Ah", "Ks"].map(card);
    hand.hole[1] = ["As", "Qs"].map(card);
    let (winner, score) = broadcast::best_five(hand, 0);
    assert_eq!(rank(&winner), score);
    assert!(winner.contains(&card("Ks")));
    assert!(!winner.contains(&card("7h")));
    assert!(score > broadcast::best_five(hand, 1).1);
}
#[test]
fn exits_use_actual_finishes_and_thresholds() {
    let mut tour = Tour::new(false, 7);
    tour.before.fill(0);
    tour.chips.fill(0);
    tour.before[..11].fill(1000);
    tour.chips[..9].fill(1000);
    tour.before[9] = 300;
    tour.before[10] = 700;
    let shots = Broadcast::complete(&tour);
    assert!(shots.contains(&Shot::Exit(vec![(9, 11), (10, 10)])));
    assert!(shots.contains(&Shot::Advance(9)));
    assert!(!shots.contains(&Shot::Advance(18)));
}
#[test]
fn terminal_replay_survives_restart_without_second_charge() {
    let old = br#"{"bank":0,"until":0,"tour":null,"last_place":null,"wins":0}"#;
    let mut profile: Profile = serde_json::from_slice(old).unwrap();
    assert!(!profile.muted);
    profile.start(false, 100, 3);
    profile.tour.as_mut().unwrap().finish = Some(4);
    profile.post(100);
    let mut restored: Profile =
        serde_json::from_slice(&serde_json::to_vec(&profile).unwrap()).unwrap();
    assert_eq!(restored.until, 700);
    assert!(restored.final_replay.is_some());
    restored.post(300);
    assert_eq!(restored.until, 700);
}
#[test]
fn sound_cues_and_decision_clock_are_distinct() {
    let mut waves = std::collections::HashSet::new();
    for cue in [
        Cue::Deal,
        Cue::Check,
        Cue::Chips,
        Cue::Raise,
        Cue::Flip,
        Cue::Pot,
        Cue::Out,
        Cue::Stage,
        Cue::AllIn,
    ] {
        let pcm = cue.samples();
        assert!(pcm.iter().any(|v| v.abs() > 1000));
        assert!(waves.insert(pcm));
    }
    let mut tour = Tour::new(false, 11);
    let mut show = Broadcast::default();
    let mut clocks = std::collections::HashSet::new();
    for actor in 0..9 {
        tour.hand.as_mut().unwrap().actor = actor;
        show.reset_clock(&tour);
        clocks.insert((show.budget * 100.) as usize);
    }
    assert!(clocks.len() >= 6);
}
fn card(text: &str) -> u8 {
    let bytes = text.as_bytes();
    let value = b"23456789TJQKA"
        .iter()
        .position(|&item| item == bytes[0])
        .unwrap();
    let suit = b"shdc".iter().position(|&item| item == bytes[1]).unwrap();
    (value + 13 * suit) as u8
}
fn score(text: &str) -> u32 {
    rank(&text.split_whitespace().map(card).collect::<Vec<_>>())
}
#[test]
fn table_venue_follows_the_field_and_stack_depth_uses_the_current_blind() {
    use screen::venue::{depth, Venue};
    for (count, expected) in [
        (27, Venue::Opening),
        (19, Venue::Opening),
        (18, Venue::Sapphire),
        (10, Venue::Sapphire),
        (9, Venue::Ruby),
        (3, Venue::Ruby),
        (2, Venue::Crown),
    ] {
        assert_eq!(Venue::field(count), expected);
    }
    assert_eq!(depth(60000, 400), "150 BB");
    assert_eq!(depth(59800, 400), "149.5 BB");
    assert_eq!(depth(59800, 800), "74.8 BB");
    assert_eq!(depth(100, 20000), "<0.1 BB");
    assert_eq!(depth(0, 400), "0 BB");
}
#[test]
#[ignore]
fn measure_full_fields_to_last_player() {
    let mut rounds = Vec::new();
    for seed in 0..160 {
        let mut tour = Tour::new(seed % 2 == 0, seed);
        loop {
            let hand = tour.hand.as_ref().unwrap();
            if !hand.done {
                let action = hand.ai(&tour.chips, &mut tour.dice);
                assert!(tour.play(action));
                continue;
            }
            assert_eq!(tour.chips.iter().sum::<i32>(), FIELD as i32 * STACK);
            if tour.chips.iter().filter(|&&stack| stack > 0).count() == 1 {
                break;
            }
            if tour.chips[0] == 0 {
                let survivor = tour.chips.iter().position(|&stack| stack > 0).unwrap();
                let swap_id = |id: &mut usize| {
                    if *id == 0 {
                        *id = survivor;
                    } else if *id == survivor {
                        *id = 0;
                    }
                };
                tour.chips.swap(0, survivor);
                for table in &mut tour.tables {
                    table.ids.iter_mut().for_each(swap_id);
                    table.marks.iter_mut().for_each(swap_id);
                    swap_id(&mut table.next_button);
                }
                tour.finish = None;
            }
            assert!(tour.number < 1000);
            tour.next();
        }
        rounds.push(tour.number);
    }
    rounds.sort_unstable();
    println!(
        "full tournaments={} median={} p90={} maximum={}",
        rounds.len(),
        rounds[79],
        rounds[143],
        rounds[159]
    );
}
#[test]
fn weak_hand_folds_after_multiple_entries_and_after_missing_flop() {
    let mut stacks = vec![60_000; 5];
    let mut hand = Hand::start(vec![0, 1, 2, 3, 4], 0, 400, &mut stacks, &mut Dice(713));
    assert!(hand.play(Move::Call, &mut stacks));
    assert!(hand.play(Move::Call, &mut stacks));
    hand.hole[hand.actor] = ["7c", "2d"].map(card);
    for seed in 1..=128 {
        assert!(matches!(hand.ai(&stacks, &mut Dice(seed)), Move::Fold));
    }
    assert!(hand.play(Move::Call, &mut stacks));
    assert!(hand.play(Move::Call, &mut stacks));
    assert!(hand.play(Move::Call, &mut stacks));
    hand.board = ["Ah", "Ks", "Qd", "9c", "Tc"].map(card);
    let raiser = hand.actor;
    let max = hand.max_bet(&stacks);
    assert!(hand.play(Move::Raise(max), &mut stacks));
    assert_ne!(hand.actor, raiser);
    hand.hole[hand.actor] = ["7c", "2d"].map(card);
    for seed in 1..=128 {
        assert!(matches!(hand.ai(&stacks, &mut Dice(seed)), Move::Fold));
    }
}
#[test]
fn heads_up_river_respects_price_and_never_uses_hidden_cards() {
    let mut stacks = vec![50_000; 2];
    let mut hand = Hand::start(vec![0, 1], 0, 400, &mut stacks, &mut Dice(4));
    hand.street = 3;
    hand.actor = 1;
    hand.board = ["Ah", "Kd", "Qc", "Js", "2d"].map(card);
    hand.hole[1] = ["8c", "3d"].map(card);
    hand.bets = vec![18_000, 0];
    hand.paid = vec![20_000, 2_000];
    hand.price = 18_000;
    stacks[0] = 0;
    stacks[1] = 18_000;
    for seed in 1..=16 {
        assert!(matches!(hand.ai(&stacks, &mut Dice(seed)), Move::Fold));
        hand.hole[0] = ["Ts", "Td"].map(card);
        assert!(matches!(hand.ai(&stacks, &mut Dice(seed)), Move::Fold));
    }
    hand.hole[1] = ["Th", "5c"].map(card);
    assert!(matches!(hand.ai(&stacks, &mut Dice(99)), Move::Call));
    hand.board = ["Ah", "Kh", "Qh", "Jh", "Th"].map(card);
    hand.hole[1] = ["7s", "2c"].map(card);
    assert!(matches!(hand.ai(&stacks, &mut Dice(99)), Move::Call));
}
#[test]
fn three_handed_queens_continue_against_shorter_stacks_four_bet_shove() {
    let mut stacks = vec![50_000, 90_000, 15_000];
    let mut hand = Hand::start(vec![0, 1, 2], 0, 400, &mut stacks, &mut Dice(23));
    assert!(hand.play(Move::Raise(900), &mut stacks));
    assert!(hand.play(Move::Raise(2600), &mut stacks));
    hand.hole[2] = ["2s", "2d"].map(card);
    let target = hand.max_bet(&stacks);
    assert!(hand.play(Move::Raise(target), &mut stacks));
    assert!(hand.play(Move::Fold, &mut stacks));
    assert_eq!(hand.actor, 1);
    hand.hole[1] = ["Qs", "Qh"].map(card);
    for seed in 1..=64 {
        assert!(matches!(hand.ai(&stacks, &mut Dice(seed)), Move::Call));
    }
}
#[test]
fn wsop_2023_ppc_hand_two_obst_folds_suited_queen_four_to_four_bet() {
    let mut chips = vec![3775000, 5110000, 8935000, 4545000, 7340000];
    let mut hand = Hand::start(vec![0, 1, 2, 3, 4], 4, 80000, &mut chips, &mut Dice(73));
    chips[1] -= 40000;
    hand.ante += 40000;
    for action in [
        Move::Raise(170000),
        Move::Fold,
        Move::Call,
        Move::Fold,
        Move::Raise(875000),
        Move::Fold,
        Move::Raise(4990000),
    ] {
        assert!(hand.play(action, &mut chips));
    }
    assert_eq!(hand.actor, 1);
    hand.hole[1] = ["Qs", "4s"].map(card);
    for seed in 1..=64 {
        assert!(matches!(hand.ai(&chips, &mut Dice(seed)), Move::Fold));
    }
}
#[test]
fn wsop_2023_ppc_hand_three_shakerchi_folds_ten_deuce_to_river_raise() {
    let mut chips = vec![4100000, 8775000, 4550000, 8525000, 3750000];
    let mut hand = Hand::start(vec![0, 1, 2, 3, 4], 4, 100000, &mut chips, &mut Dice(93));
    chips[1] -= 50000;
    hand.ante += 50000;
    hand.hole[1] = ["Ts", "2d"].map(card);
    hand.board = ["Th", "8c", "5d", "9d", "Jd"].map(card);
    for action in [
        Move::Fold,
        Move::Fold,
        Move::Raise(200000),
        Move::Fold,
        Move::Call,
        Move::Call,
        Move::Raise(175000),
        Move::Call,
        Move::Call,
        Move::Call,
        Move::Raise(225000),
        Move::Raise(700000),
    ] {
        assert!(hand.play(action, &mut chips));
    }
    assert_eq!((hand.actor, hand.street, hand.due()), (1, 3, 475000));
    assert!(matches!(hand.ai(&chips, &mut Dice(7)), Move::Fold));
}
#[test]
fn hidden_runouts_and_pockets_do_not_change_a_flop_decision() {
    let mut stacks = vec![40_000; 3];
    let mut hand = Hand::start(vec![0, 1, 2], 0, 400, &mut stacks, &mut Dice(24));
    while hand.street == 0 {
        assert!(hand.play(Move::Call, &mut stacks));
    }
    let mut alternate = hand.clone();
    alternate.board.swap(3, 4);
    for seat in 0..3 {
        if seat != hand.actor {
            alternate.hole[seat] = ["As", "Ad"].map(card);
        }
    }
    for seed in 0..16 {
        assert_eq!(
            serde_json::to_string(&hand.ai(&stacks, &mut Dice(seed))).unwrap(),
            serde_json::to_string(&alternate.ai(&stacks, &mut Dice(seed))).unwrap()
        );
    }
}
#[test]
fn table_labels_identify_the_actor_action_and_amount() {
    use dealer::{Announcement, Verb};
    let mut stacks = vec![30_000; 3];
    let mut hand = Hand::start(vec![0, 1, 2], 0, 400, &mut stacks, &mut Dice(21));
    hand.play(Move::Raise(1000), &mut stacks);
    hand.play(Move::Raise(3000), &mut stacks);
    hand.play(Move::Call, &mut stacks);
    assert_eq!(hand.announcements[1].verb, Verb::ThreeBet);
    assert_eq!(hand.announcements[1].amount, 3000);
    assert_eq!(hand.announcements[2].verb, Verb::Call);
    assert_eq!(hand.announcements[2].amount, 2600);
    let line = Announcement {
        seat: 2,
        street: 1,
        verb: Verb::AllIn,
        amount: 10_000,
    };
    assert_eq!(line.label(false), "ALL IN 10,000");
    assert_eq!(hand.announcements[1].seat, 1);
    assert_eq!(hand.announcements[1].label(true), "3-BET 至 3,000");
    assert_eq!(hand.announcements[2].label(true), "跟注 2,600");
    assert_eq!(line.label(true), "全下 10,000");
    assert_eq!(
        Announcement {
            verb: Verb::Check,
            amount: 0,
            ..line
        }
        .label(true),
        "过牌"
    );
}
#[test]
fn seat_roles_rotate_and_heads_up_blinds_match_posting() {
    for size in 2..=9 {
        for button in 0..size {
            let mut stacks = vec![60000; size];
            let hand = Hand::start((0..size).collect(), button, 400, &mut stacks, &mut Dice(71));
            for seat in 0..size {
                let role = stats::position(size, button, seat, false);
                match role {
                    "BTN/SB" | "SB" => assert_eq!(hand.bets[seat], 200),
                    "BB" => assert_eq!(hand.bets[seat], 400),
                    _ => assert_eq!(hand.bets[seat], 0),
                }
            }
        }
    }
}
#[test]
fn statistics_count_real_opportunities_and_raw_wins() {
    let mut stacks = vec![60000; 3];
    let mut hand = Hand::start(vec![1, 2, 0], 0, 400, &mut stacks, &mut Dice(12));
    for action in [
        Move::Raise(900),
        Move::Fold,
        Move::Raise(2000),
        Move::Call,
        Move::Raise(1200),
        Move::Fold,
    ] {
        assert!(hand.play(action, &mut stacks));
    }
    let result = stats::summarize(&hand, stacks[0] - 60000).unwrap();
    assert_eq!(result.hits, [1, 1, 1, 1, 0, 0]);
    assert_eq!(result.chances, [1, 1, 1, 1, 1, 0]);
    assert_eq!(result.win_hits, result.hits);
    assert_eq!(result.loss_chances, [0; 6]);
    let mut stacks = vec![60000; 3];
    let mut walked = Hand::start(vec![1, 2, 0], 0, 400, &mut stacks, &mut Dice(1));
    walked.play(Move::Fold, &mut stacks);
    walked.play(Move::Fold, &mut stacks);
    let result = stats::summarize(&walked, stacks[0] - 60000).unwrap();
    assert_eq!(result.hits, [0; 6]);
    assert_eq!(result.chances, [1, 1, 0, 0, 0, 0]);
}
#[test]
fn flop_donk_bet_removes_cbet_opportunity_and_fold_still_saw_flop() {
    let mut stacks = vec![60000; 2];
    let mut hand = Hand::start(vec![0, 1], 0, 400, &mut stacks, &mut Dice(17));
    for action in [Move::Raise(1000), Move::Call, Move::Raise(1500), Move::Fold] {
        assert!(hand.play(action, &mut stacks));
    }
    let result = stats::summarize(&hand, stacks[0] - 60000).unwrap();
    assert_eq!(result.chances, [1, 1, 0, 0, 1, 0]);
    assert_eq!(result.loss_hits, result.hits);
    hand.decisions = None;
    assert!(stats::summarize(&hand, 0).is_none());
}
#[test]
fn completed_history_survives_disk_resume_without_duplication() {
    let mut profile = Profile::default();
    profile.start(true, 700, 31);
    let tour = profile.tour.as_mut().unwrap();
    while tour.finish.is_none() {
        let hand = tour.hand.as_ref().unwrap();
        if hand.done {
            tour.next();
        } else {
            let action = hand.ai(&tour.chips, &mut tour.dice);
            tour.play(action);
        }
    }
    let number = tour.number;
    let place = tour.finish.unwrap();
    profile.post(3000);
    profile.post(3001);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("save");
    profile.store(&path).unwrap();
    let loaded = Profile::load(&path).unwrap();
    assert_eq!(loaded.history.len(), 1);
    assert_eq!(loaded.history[0].place, place);
    assert_eq!(loaded.history[0].totals.hands, number as u64);
    let mut view = lobby();
    let mut loaded = loaded;
    turn(&mut view, &mut loaded, Button::Y);
    assert!(view.page == Page::Stats);
    turn(&mut view, &mut loaded, Button::B);
    assert!(view.page == Page::Lobby);
}
#[test]
fn best_five_and_kickers() {
    let groups = [
        "As Kd 9h 7c 5d 3d 2s",
        "As Ah 9h 7c 5d 3d 2s",
        "As Ah 9h 9c 5d 3d 2s",
        "As Ah Ac 9c 5d 3d 2s",
        "As 2h 3d 4s 5c Kh Qs",
        "As 9s 8s 3s 2s Kh Qh",
        "As Ah Ac Ks Kh Kc 2c",
        "As Ah Ac Ad 3d 2d 2s",
        "As 2s 3s 4s 5s Kh Qh",
    ];
    for (index, text) in groups.iter().enumerate() {
        assert_eq!(score(text) >> 20, index as u32);
    }
    assert!(score("2s 3h 4d 5s 6c Kh Qh") > score(groups[4]));
    assert!(score("As Ah 7h 8c 9h Kc 2h") > score("Ac Ad 7h 8c 9h Qc 2h"));
}
#[test]
fn heads_up_blinds_and_action_order() {
    let mut chips = vec![60000; 2];
    let mut hand = Hand::start(vec![0, 1], 0, 400, &mut chips, &mut Dice(1));
    assert_eq!(hand.actor, 0);
    assert_eq!(hand.ante, 400);
    assert_eq!(hand.bets, [200, 400]);
    assert!(hand.play(Move::Call, &mut chips));
    assert_eq!(hand.actor, 1);
    assert!(hand.play(Move::Call, &mut chips));
    assert_eq!((hand.street, hand.actor), (1, 1));
}
#[test]
fn short_raise_does_not_reopen() {
    let mut chips = vec![4000, 1300, 4000];
    let mut hand = Hand::start(vec![0, 1, 2], 0, 400, &mut chips, &mut Dice(22));
    assert!(hand.play(Move::Raise(1000), &mut chips));
    assert!(hand.play(Move::Raise(1300), &mut chips));
    assert!(hand.play(Move::Call, &mut chips));
    assert_eq!(hand.actor, 0);
    assert!(!hand.may_raise(&chips));
    assert!(!hand.play(Move::Raise(1900), &mut chips));
}
#[test]
fn layered_pots_and_ante() {
    let mut chips = vec![300, 700, 1300];
    let mut hand = Hand::start(vec![0, 1, 2], 0, 100, &mut chips, &mut Dice(4));
    hand.board = [card("2s"), card("4d"), card("7h"), card("9c"), card("Th")];
    hand.hole = vec![
        [card("As"), card("Ah")],
        [card("Ks"), card("Kh")],
        [card("Qs"), card("Qh")],
    ];
    assert!(hand.play(Move::Raise(300), &mut chips));
    assert!(hand.play(Move::Raise(700), &mut chips));
    assert!(hand.play(Move::Call, &mut chips));
    assert!(hand.done);
    assert_eq!(chips, [1000, 800, 500]);
    assert_eq!(hand.pots.len(), 2);
    assert_eq!(hand.pots[0].shares, vec![(0, 1000)]);
    assert_eq!(hand.pots[1].shares, vec![(1, 800)]);
}
#[test]
fn all_in_call_and_raise_need_explicit_selection() {
    for action in [Move::Call, Move::Raise(3000)] {
        let mut profile = Profile::default();
        profile.start(false, 0, 11);
        let tour = profile.tour.as_mut().unwrap();
        let is_call = matches!(action, Move::Call);
        tour.chips[0] = if is_call { 300 } else { 3000 };
        let hand = Hand::start(vec![0, 1], 0, 400, &mut tour.chips, &mut Dice(2));
        tour.hand = Some(hand);
        let initial = tour.chips.clone();
        let mut view = lobby();
        let first_page = if is_call { Page::Table } else { Page::Raise };
        view.page = first_page;
        view.choice = 1;
        view.amount = 3000;
        turn(&mut view, &mut profile, Button::A);
        assert!(view.page == Page::Confirm && view.choice == 0);
        assert_eq!(profile.tour.as_ref().unwrap().chips, initial);
        turn(&mut view, &mut profile, Button::A);
        assert!(first_page == view.page);
        assert_eq!(profile.tour.as_ref().unwrap().chips, initial);
        turn(&mut view, &mut profile, Button::A);
        turn(&mut view, &mut profile, Button::B);
        assert!(first_page == view.page);
        assert_eq!(profile.tour.as_ref().unwrap().chips, initial);
        turn(&mut view, &mut profile, Button::A);
        turn(&mut view, &mut profile, Button::Right);
        turn(&mut view, &mut profile, Button::A);
        let event = profile
            .tour
            .as_ref()
            .unwrap()
            .hand
            .as_ref()
            .unwrap()
            .all_ins[0];
        assert_eq!(event.amount, initial[0]);
        assert_eq!(event.seat, 0);
        assert_eq!(
            event.kind,
            if is_call {
                poker::AllInKind::Call
            } else {
                poker::AllInKind::Raise
            }
        );
        assert!(Shot::AllIn(event).holds() && Shot::Recap.holds() && Shot::Compare(0).holds());
    }
}
#[test]
fn blinds_record_forced_all_ins_before_any_award() {
    let mut stacks = vec![100, 600];
    let hand = Hand::start(vec![0, 1], 0, 400, &mut stacks, &mut Dice(42));
    assert!(hand.done);
    assert_eq!(hand.all_ins.len(), 2);
    assert_eq!(
        (hand.all_ins[0].kind, hand.all_ins[0].amount),
        (poker::AllInKind::SmallBlind, 100)
    );
    assert_eq!(
        (hand.all_ins[1].kind, hand.all_ins[1].amount, hand.ante),
        (poker::AllInKind::BigBlind, 600, 200)
    );
    assert!(hand.pots.last().unwrap().refund);
}
#[test]
fn legacy_cooldown_shortens_once_and_preserves_credit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("save");
    fs::write(
        &path,
        br#"{"bank":4000,"until":9800,"tour":null,"last_place":7,"wins":1}"#,
    )
    .unwrap();
    for _ in 0..2 {
        let saved = Profile::load(&path).unwrap();
        assert_eq!((saved.bank, saved.until), (4000, 8600));
    }
}
#[test]
fn tie_chops_main_pot() {
    let mut chips = vec![1000; 2];
    let mut hand = Hand::start(vec![0, 1], 0, 100, &mut chips, &mut Dice(15));
    hand.board = [card("As"), card("Ks"), card("Qs"), card("Js"), card("Ts")];
    while !hand.done {
        hand.play(Move::Call, &mut chips);
    }
    assert_eq!(hand.main_winners.len(), 2);
    assert_eq!(hand.won, vec![100, 200]);
}
#[test]
fn hundreds_are_enforced_and_legacy_stacks_convert_at_the_next_deal() {
    let mut tour = Tour::new(false, 44);
    assert!(!tour.play(Move::Raise(950)));
    let hand = tour.hand.as_ref().unwrap();
    assert_eq!(hand.raise_target(1237, &tour.chips), 1200);
    while !tour.hand.as_ref().unwrap().done {
        tour.play(Move::Call);
    }
    let sum = tour.chips.iter().sum::<i32>();
    let excess = tour.chips[1] - 37;
    tour.chips[1] = 37;
    tour.chips[2] += excess;
    let mut snapshot = serde_json::to_value(&tour).unwrap();
    snapshot["hand"]
        .as_object_mut()
        .unwrap()
        .remove("chip_unit");
    let mut resumed: Tour = serde_json::from_value(snapshot).unwrap();
    assert_eq!(resumed.hand.as_ref().unwrap().chip_unit, 1);
    resumed.next();
    assert_eq!(resumed.before.iter().sum::<i32>(), sum);
    assert!(resumed.before[1] >= 100);
    assert!(resumed.before.iter().all(|value| value % 100 == 0));
    assert_eq!(resumed.hand.as_ref().unwrap().chip_unit, 100);
}
#[test]
fn unmade_draws_use_multiple_legal_bet_sizes_and_can_check() {
    let mut stacks = vec![60000; 2];
    let mut hand = Hand::start(vec![0, 1], 0, 400, &mut stacks, &mut Dice(70));
    for action in [Move::Raise(1200), Move::Call, Move::Call] {
        assert!(hand.play(action, &mut stacks));
    }
    hand.board = ["Kh", "8h", "2c", "Js", "Kd"].map(card);
    hand.hole[hand.actor] = ["6h", "5h"].map(card);
    let mut sizes = std::collections::HashSet::new();
    let mut checks = 0;
    for seed in 0..128 {
        match hand.ai(&stacks, &mut Dice(seed)) {
            Move::Raise(target) => {
                assert_eq!(target % 100, 0);
                sizes.insert(target);
            }
            Move::Call => checks += 1,
            Move::Fold => panic!("free check"),
        }
    }
    assert!(checks > 0 && sizes.len() >= 2);
}
#[test]
fn championship_time_and_persistent_cooldown() {
    let mut profile = Profile::default();
    for (index, place) in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10].into_iter().enumerate() {
        assert!(profile.start(true, 1000, index as u64));
        profile.tour.as_mut().unwrap().finish = Some(place);
        profile.post(1000);
        profile.post(1000);
        assert_eq!(
            profile.bank,
            [1800, 3000, 3600, 3000, 2400, 1800, 1200, 600, 0, 0][index]
        );
    }
    assert_eq!(profile.until, 1600);
    assert!(!profile.start(false, 1599, 5));
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("save");
    profile.store(&path).unwrap();
    let mut loaded = Profile::load(&path).unwrap();
    assert!(loaded.start(false, 1600, 5));
    loaded.store(&path).unwrap();
    assert_eq!(
        serde_json::to_vec(&loaded).unwrap(),
        serde_json::to_vec(&Profile::load(&path).unwrap()).unwrap()
    );
}
#[test]
fn tournaments_preserve_chips_and_finish() {
    let mut titles = 0;
    let mut final_tables = 0;
    let mut payouts = 0;
    for seed in 0..240 {
        let mut tour = Tour::new(seed % 2 == 0, seed);
        while tour.finish.is_none() {
            let hand = tour.hand.as_ref().unwrap();
            assert!(tour
                .chips
                .iter()
                .chain(&hand.bets)
                .chain(&hand.paid)
                .chain(&hand.won)
                .all(|amount| amount % 100 == 0));
            if hand.done {
                assert_eq!(tour.chips.iter().sum::<i32>(), FIELD as i32 * STACK);
                assert!(tour.chips.iter().all(|&stack| stack >= 0));
                if hand.fee > 0 {
                    payouts += 1;
                }
                if tour.tables.len() == 1 {
                    final_tables += 1;
                }
                assert!(tour.number < 1500);
                tour.next();
            } else {
                let action = hand.ai(&tour.chips, &mut tour.dice);
                assert!(tour.play(action));
            }
        }
        assert_eq!(tour.chips.iter().sum::<i32>(), FIELD as i32 * STACK);
        if tour.finish == Some(1) {
            titles += 1;
        }
    }
    assert!(titles > 0 && final_tables > 0 && payouts > 0);
}
