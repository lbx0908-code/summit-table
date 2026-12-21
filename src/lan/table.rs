//! Authoritative single-table game. Only `View` and `Player` belong on the wire.
use crate::duel::LEVELS;
use crate::poker::{rank, small_blind, Hand, Move, STACK};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Player {
    pub chips: i32,
    pub bet: i32,
    pub live: bool,
    pub in_hand: bool,
    pub hole: Option<[u8; 2]>,
    pub award: i32,
    pub net: i32,
    pub note: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct View {
    pub turn: u64,
    pub number: usize,
    pub button: usize,
    pub bb: i32,
    pub ante: i32,
    pub board: Vec<u8>,
    pub pot: i32,
    pub actor: Option<usize>,
    pub due: i32,
    pub min_raise: Option<i32>,
    pub max_raise: i32,
    pub players: Vec<Player>,
    pub done: bool,
    pub champion: Option<usize>,
    pub log: Vec<String>,
    pub showdown: bool,
}

// A Hand uses compressed seats. The chips vector always uses the original lobby IDs.
pub struct Table {
    hand: Hand,
    chips: Vec<i32>,
    number: usize,
    turn: u64,
}

fn random_index(limit: usize) -> Result<usize, String> {
    debug_assert!((1..=52).contains(&limit));
    // Reject the incomplete interval to avoid bias when limit does not divide 256.
    let cutoff = 256 - 256 % limit;
    loop {
        let mut byte = [0u8];
        getrandom::fill(&mut byte).map_err(|_| "无法读取系统随机数，未发牌".to_string())?;
        let value = usize::from(byte[0]);
        if value < cutoff {
            return Ok(value % limit);
        }
    }
}

fn big_offset(count: usize) -> usize {
    if count == 2 {
        1
    } else {
        2
    }
}

impl Table {
    pub fn new(count: usize) -> Result<Self, String> {
        if !(2..=9).contains(&count) {
            return Err("牌桌需要 2 至 9 名玩家".into());
        }
        Self::deal(vec![STACK; count], None, 1, 1)
    }

    fn deal(
        mut chips: Vec<i32>,
        old_big: Option<usize>,
        number: usize,
        turn: u64,
    ) -> Result<Self, String> {
        let ids: Vec<_> = (0..chips.len()).filter(|&id| chips[id] > 0).collect();
        let count = ids.len();
        if count < 2 {
            return Err("冠军已产生，比赛结束".into());
        }
        // Rotate the big blind first, including the transition to heads-up play.
        let button = if let Some(old) = old_big {
            let big = ids.iter().position(|&id| id > old).unwrap_or(0);
            (big + count - big_offset(count)) % count
        } else {
            random_index(count)?
        };
        let mut deck = std::array::from_fn(|i| i as u8);
        for end in (1..deck.len()).rev() {
            deck.swap(end, random_index(end + 1)?);
        }
        let level = ((number - 1) / 4).min(LEVELS.len() - 1);
        let bb = LEVELS[level].min(STACK * chips.len() as i32);
        let hand = Hand::start_with_deck(ids, button, bb, &mut chips, deck);
        Ok(Self {
            hand,
            chips,
            number,
            turn,
        })
    }

    fn big(&self) -> usize {
        let count = self.hand.ids.len();
        (self.hand.button + big_offset(count)) % count
    }

    fn check_turn(&self, turn: u64) -> Result<(), String> {
        if turn != self.turn {
            return Err("牌局已更新，请按最新牌面操作".into());
        }
        Ok(())
    }

    pub fn act(&mut self, id: usize, turn: u64, action: Move) -> Result<(), String> {
        self.check_turn(turn)?;
        let h = &mut self.hand;
        if h.done {
            return Err("本手已结束".into());
        }
        if h.ids[h.actor] != id {
            return Err("还没轮到你行动".into());
        }
        if matches!(action, Move::Fold) && h.due() == 0 {
            return Err("当前可过牌，不能弃牌".into());
        }
        if !h.play(action, &mut self.chips) {
            return Err("当前不能加注或加注金额无效".into());
        }
        self.turn += 1;
        Ok(())
    }

    pub fn next(&mut self, turn: u64) -> Result<(), String> {
        self.check_turn(turn)?;
        if !self.hand.done {
            return Err("本手尚未结束".into());
        }
        let old_big = self.hand.ids[self.big()];
        // Keep the settled hand intact if dealing fails.
        *self = Self::deal(
            self.chips.clone(),
            Some(old_big),
            self.number + 1,
            self.turn + 1,
        )?;
        Ok(())
    }

    fn note(&self, seat: usize, reveal: bool) -> String {
        let h = &self.hand;
        if !h.live[seat] {
            return "弃牌".into();
        }
        if reveal {
            let mut cards = h.board.to_vec();
            cards.extend(h.hole[seat]);
            let kind = (rank(&cards) >> 20) as usize;
            return [
                "高牌",
                "一对",
                "两对",
                "三条",
                "顺子",
                "同花",
                "葫芦",
                "四条",
                "同花顺",
            ][kind]
                .into();
        }
        if h.done {
            return "赢得底池".into();
        }
        if self.chips[h.ids[seat]] == 0 {
            return "全下".into();
        }
        if let Some(line) = h
            .announcements
            .iter()
            .rev()
            .find(|a| a.seat == seat && a.street == h.street)
        {
            return line.label(true);
        }
        if h.street == 0 && h.bets[seat] > 0 {
            return if seat == self.big() {
                "大盲"
            } else {
                "小盲"
            }
            .into();
        }
        String::new()
    }

    pub fn view(&self, observer: usize) -> View {
        let h = &self.hand;
        let big = self.big();
        let small = (big + h.ids.len() - 1) % h.ids.len();
        let showdown = h.done && h.showdown;
        let actor = (!h.done).then(|| h.ids[h.actor]);
        let min_raise = h
            .may_raise(&self.chips)
            .then(|| h.minimum().min(h.max_bet(&self.chips)));
        let mut players: Vec<_> = self
            .chips
            .iter()
            .map(|&chips| Player {
                chips,
                bet: 0,
                live: false,
                in_hand: false,
                hole: None,
                award: 0,
                net: 0,
                note: "已淘汰".into(),
            })
            .collect();
        for (seat, &id) in h.ids.iter().enumerate() {
            let player = &mut players[id];
            player.in_hand = true;
            player.live = h.live[seat];
            player.bet = h.bets[seat];
            let reveal = showdown && h.live[seat];
            if id == observer || reveal {
                player.hole = Some(h.hole[seat]);
            }
            player.note = self.note(seat, reveal);
            if h.done {
                player.net = h.won[seat] - h.paid[seat] - if seat == big { h.ante } else { 0 };
            }
        }

        let mut log = Vec::new();
        let start = h.announcements.len().saturating_sub(12);
        if start == 0 {
            log.push(format!(
                "{}号 小盲 {}",
                h.ids[small] + 1,
                h.paid[small].min(small_blind(h.bb))
            ));
            log.push(format!(
                "{}号 大盲 {} · 前注 {}",
                h.ids[big] + 1,
                h.paid[big].min(h.bb),
                h.ante
            ));
        }
        for line in &h.announcements[start..] {
            let street = ["翻前", "翻牌", "转牌", "河牌"][line.street];
            log.push(format!(
                "{street} · {}号 {}",
                h.ids[line.seat] + 1,
                line.label(true)
            ));
        }
        let mut pot = h.ante + h.paid.iter().sum::<i32>();
        let mut champion = None;
        if h.done {
            for (index, pool) in h.pots.iter().enumerate() {
                let label = if pool.refund {
                    "退款".into()
                } else if index == 0 {
                    "主池".into()
                } else {
                    format!("边池 {index}")
                };
                for &(seat, amount) in &pool.shares {
                    let id = h.ids[seat];
                    if pool.refund {
                        pot -= amount;
                    } else {
                        players[id].award += amount;
                    }
                    log.push(format!("{label} · {}号 +{amount}", id + 1));
                }
            }
            let mut survivors = (0..self.chips.len()).filter(|&id| self.chips[id] > 0);
            let first = survivors.next();
            if survivors.next().is_none() {
                champion = first;
            }
        }
        View {
            turn: self.turn,
            number: self.number,
            button: h.ids[h.button],
            bb: h.bb,
            ante: h.ante,
            board: h.board[..h.visible()].to_vec(),
            pot,
            actor,
            due: actor.map_or(0, |id| h.due().min(self.chips[id])),
            min_raise,
            max_raise: min_raise.map_or(0, |_| h.max_bet(&self.chips)),
            players,
            done: h.done,
            champion,
            log,
            showdown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poker::CHIP;

    // Fixed deals: pairs of eights, tens and aces on an unpaired board.
    // Prepare the full deck up front to cover settlement during blind posting.
    fn fixture(stacks: &[i32]) -> Table {
        let size = stacks.len();
        let mut chips = stacks.to_vec();
        let mut deck = std::array::from_fn(|i| i as u8);
        let mut place = |pos: usize, card: u8| {
            let old = deck.iter().position(|&c| c == card).unwrap();
            deck.swap(pos, old);
        };
        for seat in 0..size {
            let card = [6, 8, 12][seat];
            place(seat, card);
            place(seat + size, card + 13);
        }
        for (offset, card) in [(1, 0), (2, 14), (3, 29), (5, 46), (7, 9)] {
            place(2 * size + offset, card);
        }
        let hand = Hand::start_with_deck((0..size).collect(), 0, LEVELS[0], &mut chips, deck);
        Table {
            hand,
            chips,
            number: 1,
            turn: 1,
        }
    }

    fn play(t: &mut Table, action: Move) {
        let v = t.view(0);
        t.act(v.actor.unwrap(), v.turn, action).unwrap();
        assert_eq!(t.turn, v.turn + 1);
    }

    #[test]
    fn opening_views_show_only_dealt_public_cards_and_my_own_pair() {
        for count in [0, 1, 10, usize::MAX] {
            assert!(Table::new(count).is_err());
        }
        for count in 2..=9 {
            let mut t = Table::new(count).unwrap();
            let v = t.view(0);
            assert_eq!(
                (v.turn, v.number, v.bb, v.ante, v.pot),
                (1, 1, 1200, 1200, 3000)
            );
            let mut cards: Vec<_> = t.hand.hole.iter().flatten().copied().collect();
            cards.extend(t.hand.board);
            cards.sort_unstable();
            cards.dedup();
            assert_eq!(cards.len(), 2 * count + 5);
            for visible in [0, 3, 4, 5] {
                for observer in 0..count {
                    let view = t.view(observer);
                    assert!(!view.done && !view.showdown);
                    assert_eq!(view.board, t.hand.board[..visible]);
                    assert_eq!(view.players.len(), count);
                    for (id, player) in view.players.iter().enumerate() {
                        assert_eq!(player.hole, (id == observer).then_some(t.hand.hole[id]));
                        assert!(player.in_hand && player.live);
                        assert_eq!((player.award, player.net), (0, 0));
                    }
                    let wire = serde_json::to_value(&view).unwrap();
                    for key in ["hand", "deck", "seed", "dice", "hole", "decisions", "paid"] {
                        assert!(wire.get(key).is_none());
                    }
                    let _: View = serde_json::from_value(wire).unwrap();
                }
                for _ in 0..count {
                    play(&mut t, Move::Call);
                }
            }
            let v = t.view(0);
            assert!(v.done && v.showdown);
            assert!(v.players.iter().all(|p| p.hole.is_some()));
            assert_eq!(v.players.iter().map(|p| p.net).sum::<i32>(), 0);
            assert_eq!(
                v.players.iter().map(|p| p.chips).sum::<i32>(),
                count as i32 * STACK
            );
        }
    }

    #[test]
    fn invalid_actions_do_not_change_turn_or_stack_and_a_fold_win_stays_private() {
        let mut t = fixture(&[STACK; 2]);
        let original = serde_json::to_value(t.view(0)).unwrap();
        assert!(t.next(1).is_err());
        assert!(t.act(1, 1, Move::Call).is_err());
        assert!(t.act(usize::MAX, 1, Move::Call).is_err());
        assert!(t.act(0, 0, Move::Call).is_err());
        for target in [i32::MIN, 0, 1200, 2300, 2401, STACK + CHIP, i32::MAX] {
            assert!(t.act(0, 1, Move::Raise(target)).is_err());
        }
        assert_eq!(serde_json::to_value(t.view(0)).unwrap(), original);
        play(&mut t, Move::Call);
        assert_eq!(t.view(1).due, 0);
        assert!(t.act(1, 2, Move::Fold).is_err());
        play(&mut t, Move::Raise(2400));
        assert!(t.act(0, 1, Move::Fold).is_err());
        play(&mut t, Move::Fold);
        let v = t.view(0);
        assert!(v.done && !v.showdown && v.board.is_empty());
        assert_eq!(v.players[1].hole, None);
        assert_eq!(v.players[1].note, "赢得底池");
        assert_eq!(t.view(1).players[0].hole, None);
        assert!(t.act(0, v.turn, Move::Call).is_err());
        assert!(t.next(v.turn - 1).is_err());
        t.next(v.turn).unwrap();
        assert_eq!(t.turn, v.turn + 1);
        assert!(t.next(v.turn).is_err());
    }

    #[test]
    fn folded_cards_and_hand_strength_stay_private_at_showdown() {
        let mut t = fixture(&[STACK; 3]);
        play(&mut t, Move::Fold);
        while !t.hand.done {
            play(&mut t, Move::Call);
        }
        let v = t.view(1);
        assert!(v.showdown && v.players[0].in_hand && !v.players[0].live);
        assert_eq!(v.players[0].hole, None);
        assert_eq!(v.players[0].note, "弃牌");
        assert_eq!(v.players[2].note, "一对");
        assert_eq!(t.view(0).players[0].hole, Some([6, 19]));
        assert!(t.view(usize::MAX).players[1..]
            .iter()
            .all(|p| p.hole.is_some()));
    }

    #[test]
    fn short_raise_is_allowed_but_does_not_reopen_an_earlier_call() {
        let mut t = fixture(&[90000, 1600, 88400]);
        play(&mut t, Move::Call);
        let v = t.view(1);
        assert_eq!((v.min_raise, v.max_raise), (Some(1600), 1600));
        assert!(t.act(1, v.turn, Move::Raise(1500)).is_err());
        play(&mut t, Move::Raise(1600));
        play(&mut t, Move::Call);
        let v = t.view(0);
        assert_eq!((v.due, v.min_raise), (400, None));
        assert!(t.act(0, v.turn, Move::Raise(2800)).is_err());
    }

    #[test]
    fn settlement_separates_main_side_and_uncalled_chips() {
        let mut t = fixture(&[168800, 7000, 4200]);
        play(&mut t, Move::Raise(30000));
        assert_eq!(t.view(1).due, 6400);
        play(&mut t, Move::Call);
        assert_eq!(t.view(2).due, 1800);
        play(&mut t, Move::Call);
        let v = t.view(2);
        assert!(v.done && v.showdown);
        assert_eq!(v.pot, 18200);
        assert_eq!(
            v.players.iter().map(|p| p.award).collect::<Vec<_>>(),
            [0, 8000, 10200]
        );
        assert_eq!(
            v.players.iter().map(|p| p.net).collect::<Vec<_>>(),
            [-7000, 1000, 6000]
        );
        for line in [
            "主池 · 3号 +10200",
            "边池 1 · 2号 +8000",
            "退款 · 1号 +23000",
        ] {
            assert!(v.log.iter().any(|l| l == line));
        }
        assert_eq!(t.chips.iter().sum::<i32>(), 3 * STACK);
    }

    #[test]
    fn posting_blinds_can_settle_the_dealt_hand_immediately() {
        let mut t = fixture(&[119900, 100]);
        let v = t.view(0);
        assert!(v.done && v.showdown && v.actor.is_none());
        assert_eq!((v.pot, v.ante, v.players[1].award), (200, 0, 200));
        assert_eq!(v.players[0].chips, 119800);
        assert_eq!(v.players[1].chips, 200);
        assert_eq!(v.champion, None);
        t.next(v.turn).unwrap();
        let next = t.view(0);
        assert_eq!((next.number, next.turn, next.button), (2, 2, 1));
        assert!(next.done && next.showdown);
        assert_eq!(t.chips.iter().sum::<i32>(), 2 * STACK);
    }

    #[test]
    fn seat_zero_can_bust_and_watch_the_remaining_heads_up_game() {
        let mut t = fixture(&[3000, 90000, 87000]);
        play(&mut t, Move::Raise(3000));
        while !t.hand.done {
            play(&mut t, Move::Call);
        }
        assert_eq!(t.chips[0], 0);
        assert_eq!(t.view(0).champion, None);
        t.next(t.turn).unwrap();
        let v = t.view(0);
        assert_eq!((v.button, v.actor), (2, Some(2)));
        assert_eq!((v.players[1].bet, v.players[2].bet), (1200, 600));
        assert!(!v.players[0].in_hand && !v.players[0].live);
        assert!(v.players.iter().all(|p| p.hole.is_none()));
        assert!(t.act(0, v.turn, Move::Call).is_err());
        play(&mut t, Move::Fold);
        t.next(t.turn).unwrap();
        assert_eq!(t.view(0).button, 1);
    }

    #[test]
    fn tournament_closes_only_after_the_last_payout() {
        // The big blind needs enough to cover the shove *after* paying the ante.
        let mut t = fixture(&[58000, 62000]);
        play(&mut t, Move::Raise(58000));
        assert_eq!(t.view(1).champion, None);
        play(&mut t, Move::Call);
        let v = t.view(0);
        assert_eq!(v.champion, Some(1));
        assert_eq!(v.players[1].chips, 2 * STACK);
        assert!(t.next(v.turn).is_err());
        assert_eq!(t.turn, v.turn);
    }

    #[test]
    fn blinds_increase_every_four_hands() {
        let mut t = Table::new(9).unwrap();
        let first = t.view(0).button;
        for hand in 0..9 {
            let v = t.view(0);
            assert_eq!(
                (v.number, v.bb, v.button),
                (hand + 1, LEVELS[hand / 4], (first + hand) % 9)
            );
            while !t.hand.done {
                play(&mut t, Move::Fold);
            }
            t.next(t.turn).unwrap();
        }
    }
}
