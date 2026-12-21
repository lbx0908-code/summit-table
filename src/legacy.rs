//! One-way import of a compatible 0.7 tournament. Classic still owns its file,
//! time credits, completed games, preferences and replays.
use crate::classic::profile::Profile;
use crate::duel::Career;
use crate::poker::{Hand, Tour, TournamentEvent, TournamentEventKind, BLINDS, CHIP, FIELD, STACK};
use serde::Serialize;
use std::{fs::File, io::Read, path::Path};

const TOTAL: i32 = STACK * FIELD as i32;
const MAX_PROFILE_BYTES: u64 = 4 * 1024 * 1024;

/// The caller must also have the save lock and know the new file was absent.
/// Never call Profile::load here. It can rewrite classic time credits on read.
pub(crate) fn import_legacy(career: &mut Career, path: &Path) -> bool {
    // Include every persisted field, even preferences and records for other modes.
    if !same_state(career, &Career::default()) {
        return false;
    }
    let Some(tour) = read_tour(path) else {
        return false;
    };
    career.tournament = Some(tour);
    true
}

fn same_state<T: Serialize>(a: &T, b: &T) -> bool {
    matches!((serde_json::to_vec(a), serde_json::to_vec(b)), (Ok(a), Ok(b)) if a == b)
}

fn read_tour(path: &Path) -> Option<Tour> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_PROFILE_BYTES {
        return None;
    }
    let mut bytes = vec![];
    File::open(path).ok()?.take(MAX_PROFILE_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_PROFILE_BYTES {
        return None;
    }
    let profile: Profile = serde_json::from_slice(&bytes).ok()?;
    // A first 0.7 game can have version 0. Version 1 changed time credits only.
    if profile.rules_version > 1 || profile.final_replay.is_some() || profile.tour.is_none() {
        return None;
    }
    // Serde defaults could otherwise accept missing fields, or silently discard
    // fields from a future ruleset. Only the documented 0.7 shape passes.
    let mut raw: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    if serde_json::to_value(&profile).ok()? != raw {
        return None;
    }
    let mut tour: Tour = serde_json::from_value(raw.get_mut("tour")?.take()).ok()?;
    let hand = tour.hand.as_ref()?;
    if tour.squid || tour.finish.is_some() || !(1..=1_000_000).contains(&tour.number)
        || !valid_tables(&tour, hand) || !valid_stats(&tour, hand) || !replays(&tour, hand)
    {
        return None;
    }
    add_known_eliminations(&mut tour);
    Some(tour)
}

fn valid_tables(tour: &Tour, hand: &Hand) -> bool {
    if tour.before.len() != FIELD || tour.chips.len() != FIELD
        || !tour.before.iter().chain(&tour.chips).all(|&n| (0..=TOTAL).contains(&n) && n % CHIP == 0)
        || tour.before.iter().sum::<i32>() != TOTAL || tour.before[0] == 0
        || (hand.done && (tour.chips[0] == 0 || tour.alive() < 2))
    {
        return false;
    }
    if tour.number == 1 && (tour.before.iter().any(|&n| n != STACK)
        || !tour.tables.iter().flat_map(|table| table.ids.iter().copied()).eq(0..FIELD))
    {
        return false;
    }
    let seated = tour.before.iter().filter(|&&n| n > 0).count();
    let count = seated.div_ceil(9);
    // Classic heads-up continues on its existing table. Harbor starts a
    // separate championship. Never replace a live two-player hand.
    if seated < 3 || tour.tables.len() != count || hand.ids != tour.tables[0].ids
        || !hand.ids.contains(&0) || hand.button >= hand.ids.len()
    {
        return false;
    }
    let mut seen = [false; FIELD];
    for (index, table) in tour.tables.iter().enumerate() {
        let ids = &table.ids;
        if !(seated / count..=seated.div_ceil(count)).contains(&ids.len())
            || table.fee != 0 || !table.marks.is_empty() || !ids.contains(&table.next_button)
        {
            return false;
        }
        for &id in ids {
            if id >= FIELD || seen[id] || tour.before[id] == 0 {
                return false;
            }
            seen[id] = true;
        }
        if index == 0 {
            let next = if hand.done {
                (1..=ids.len()).map(|step| ids[(hand.button + step) % ids.len()])
                    .find(|&id| tour.chips[id] > 0)
            } else {
                Some(ids[hand.button])
            };
            if next != Some(table.next_button) {
                return false;
            }
        } else {
            // Other tables already settled. Their action logs aren't stored.
            let sum = |chips: &[i32]| ids.iter().map(|&id| chips[id]).sum::<i32>();
            if tour.chips[table.next_button] == 0 || sum(&tour.before) != sum(&tour.chips) {
                return false;
            }
        }
    }
    (0..FIELD).all(|id| seen[id] || (tour.before[id] == 0 && tour.chips[id] == 0))
}

fn valid_stats(tour: &Tour, hand: &Hand) -> bool {
    let s = &tour.stats;
    let completed = (tour.number - usize::from(!hand.done)) as u64;
    s.hands == completed && s.net_wins <= completed
        && s.chances[0] == completed && s.chances[1] == completed
        && (0..6).all(|i| {
            s.hits[i] <= s.chances[i] && s.chances[i] <= completed
                && s.win_hits[i] <= s.win_chances[i] && s.win_chances[i] <= s.net_wins
                && s.loss_hits[i] <= s.loss_chances[i] && s.loss_chances[i] <= completed - s.net_wins
                && s.win_hits[i] + s.loss_hits[i] <= s.hits[i]
                && s.win_chances[i] + s.loss_chances[i] <= s.chances[i]
        })
}

/// Restore exactly the consumed positions of Hand::start_with_deck. Burned
/// and undealt cards aren't read by the engine. Never advance the saved RNG.
fn deck_for(hand: &Hand) -> Option<[u8; 52]> {
    let n = hand.ids.len();
    if !(3..=9).contains(&n) || hand.hole.len() != n {
        return None;
    }
    let mut used = [false; 52];
    for &card in hand.hole.iter().flatten().chain(&hand.board) {
        if std::mem::replace(used.get_mut(card as usize)?, true) {
            return None;
        }
    }
    let mut deck = [u8::MAX; 52];
    for (seat, &[first, second]) in hand.hole.iter().enumerate() {
        deck[seat] = first;
        deck[n + seat] = second;
    }
    for (offset, card) in [1, 2, 3, 5, 7].into_iter().zip(hand.board) {
        deck[2 * n + offset] = card;
    }
    let mut unused = (0..52u8).filter(|&card| !used[card as usize]);
    for slot in deck.iter_mut().filter(|slot| **slot == u8::MAX) {
        *slot = unused.next()?;
    }
    Some(deck)
}

fn replays(tour: &Tour, hand: &Hand) -> bool {
    if hand.chip_unit != CHIP || hand.bb != BLINDS[tour.level()] {
        return false;
    }
    let (Some(deck), Some(log)) = (deck_for(hand), hand.decisions.as_deref()) else {
        return false;
    };
    let mut chips = tour.before.clone();
    let mut replay = Hand::start_with_deck(hand.ids.clone(), hand.button, hand.bb, &mut chips, deck);
    // Only the actions are input. The current engine must independently
    // produce all seat indices, arrays, bets, pots, messages and awards.
    log.iter().all(|step| replay.play(step.action, &mut chips))
        && hand.ids.iter().all(|&id| chips[id] == tour.chips[id])
        && same_state(&replay, hand)
}

fn add_known_eliminations(tour: &mut Tour) {
    let Some(hand) = &tour.hand else { return };
    // Older standings and merges are unknown. A zero stack at an unfinished
    // table can still win the pot, so only count players at settled tables.
    let out: Vec<_> = (0..FIELD).filter(|&id| {
        tour.before[id] > 0 && tour.chips[id] == 0 && (hand.done || !hand.ids.contains(&id))
    }).collect();
    if out.is_empty() {
        return;
    }
    let remaining = tour.before.iter().filter(|&&n| n > 0).count() - out.len();
    for &id in &out {
        let higher = out.iter().filter(|&&other| tour.before[other] > tour.before[id]).count();
        tour.places[id] = remaining + 1 + higher;
    }
    tour.last_eliminated = out.clone();
    tour.events.push(TournamentEvent {
        hand: tour.number,
        kind: TournamentEventKind::Elimination,
        players: out,
        from_tables: tour.tables.len(),
        to_tables: tour.tables.len(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duel::{Beat, Game, Input, Mode, Session};
    use serde_json::{json, Value};
    use std::fs;

    fn classic() -> Profile {
        let mut old = Profile::default();
        assert!(old.start(false, 1, 37));
        old
    }

    fn save(data: &[u8]) -> tempfile::TempDir {
        let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        fs::write(dir.path().join("profile.json"), data).unwrap();
        dir
    }

    #[test]
    fn classic_action_and_rng_survive_a_one_way_copy() {
        let mut old = classic();
        let tour = old.tour.as_mut().unwrap();
        assert!(tour.play(serde_json::from_value(json!("Call")).unwrap()));
        let bytes = serde_json::to_vec_pretty(&old).unwrap();
        let dir = save(&bytes);
        let path = dir.path().join("profile.json");
        let mut career = Career::default();
        assert!(import_legacy(&mut career, &path));
        let old_tour = old.tour.as_ref().unwrap();
        let copied = career.tournament.as_ref().unwrap();
        assert_eq!(copied.dice.0, old_tour.dice.0);
        assert_eq!(copied.chips, old_tour.chips);
        assert_eq!(copied.before, old_tour.before);
        assert_eq!(serde_json::to_value(&copied.hand).unwrap(), serde_json::to_value(&old_tour.hand).unwrap());
        let after = serde_json::to_vec(&career).unwrap();
        assert!(!import_legacy(&mut career, &path));
        assert_eq!(serde_json::to_vec(&career).unwrap(), after);
        let mut session = Session::new(career);
        session.enter(Mode::Tournament, 99);
        assert_eq!(session.tournament().number, 1);
        assert_eq!(session.game().hand.decisions.as_ref().unwrap().len(), 1);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn a_live_all_in_is_not_an_elimination() {
        let mut old = classic();
        let tour = old.tour.as_mut().unwrap();
        let hand = tour.hand.as_ref().unwrap();
        let id = hand.ids[hand.actor];
        assert!(tour.play(serde_json::from_value(json!({"Raise": STACK})).unwrap()));
        let dir = save(&serde_json::to_vec(&old).unwrap());
        let mut career = Career::default();
        assert!(import_legacy(&mut career, &dir.path().join("profile.json")));
        let tour = career.tournament.unwrap();
        assert_eq!(tour.chips[id], 0);
        assert_eq!(tour.places[id], 0);
        assert!(!tour.last_eliminated.contains(&id));
    }

    #[test]
    fn a_settled_hand_resumes_at_results_before_the_next_deal() {
        let mut old = classic();
        old.rules_version = 1;
        old.muted = true;
        old.bank = 1800;
        old.wins = 1;
        let tour = old.tour.as_mut().unwrap();
        while !tour.hand.as_ref().unwrap().done {
            assert!(tour.play(serde_json::from_value(json!("Call")).unwrap()));
        }
        let bytes = serde_json::to_vec(&old).unwrap();
        let dir = save(&bytes);
        let path = dir.path().join("profile.json");
        let mut career = Career::default();
        assert!(import_legacy(&mut career, &path));
        assert!(!career.muted);
        assert_eq!(career.wins, 0);
        let mut session = Session::new(career);
        session.enter(Mode::Tournament, 99);
        assert_eq!(session.beat, Beat::Result);
        assert_eq!(session.tournament().stats.hands, 1);
        session.key(Input::Ok);
        assert_eq!(session.tournament().number, 2);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn unrelated_progress_stops_import_too() {
        let dir = save(&serde_json::to_vec(&classic()).unwrap());
        let path = dir.path().join("profile.json");
        let mut career = Career::default();
        career.tournament_record.places[3] = 1;
        for mut existing in [
            career,
            Career { duel: Some(Game::new(Mode::Duel, 13)), ..Career::default() },
            Career { muted: true, ..Career::default() },
            Career { losses: 1, ..Career::default() },
        ] {
            let bytes = serde_json::to_vec(&existing).unwrap();
            assert!(!import_legacy(&mut existing, &path));
            assert_eq!(serde_json::to_vec(&existing).unwrap(), bytes);
        }
    }

    #[test]
    fn incompatible_or_corrupt_snapshots_are_untouched() {
        let original = serde_json::to_value(classic()).unwrap();
        let dir = save(b"{");
        let path = dir.path().join("profile.json");
        let mut career = Career::default();
        assert!(!import_legacy(&mut career, &path));
        assert_eq!(fs::read(&path).unwrap(), b"{");
        for (key, invalid) in [
            ("/rules_version", json!(2)),
            ("/tour", Value::Null),
            ("/tour/finish", json!(3)),
            ("/tour/squid", json!(true)),
            ("/tour/number", json!(0)),
            ("/tour/stats/hands", json!(u64::MAX)),
            ("/tour/chips", json!([1, 2])),
            ("/tour/chips/0", json!(0)),
            ("/tour/before/2", json!(i32::MAX)),
            ("/tour/tables/0/ids/0", json!(1)),
            ("/tour/tables/1/ids/0", json!(FIELD)),
            ("/tour/tables/2/next_button", json!(FIELD)),
            ("/tour/tables/0/marks", json!([1])),
            ("/tour/hand/decisions", json!([{"street": 0, "id": 3, "action": {"Raise": 1}, "paid": 1, "can_raise": true}])),
            ("/tour/hand", Value::Null),
            ("/tour/hand/chip_unit", json!(1)),
            ("/tour/hand/bb", json!(0)),
            ("/tour/hand/button", json!(usize::MAX)),
            ("/tour/hand/actor", json!(usize::MAX)),
            ("/tour/hand/street", json!(4)),
            ("/tour/hand/live", json!([])),
            ("/tour/hand/paid/0", json!(i32::MIN)),
            ("/tour/hand/decisions", Value::Null),
            ("/tour/hand/board/0", json!(52)),
            ("/tour/hand/hole/0/0", original["tour"]["hand"]["board"][0].clone()),
            ("/tour/hand/main_winners", json!([77])),
        ] {
            let mut corrupt = original.clone();
            *corrupt.pointer_mut(key).unwrap() = invalid;
            let bytes = serde_json::to_vec(&corrupt).unwrap();
            fs::write(&path, &bytes).unwrap();
            assert!(!import_legacy(&mut career, &path), "accepted {key}");
            assert!(same_state(&career, &Career::default()));
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        fs::remove_file(&path).unwrap();
        assert!(!import_legacy(&mut career, &path));
        assert!(!path.exists());
    }
}
