use crate::classic::poker::{Hand, Move};
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Totals {
    pub hands: u64,
    pub net_wins: u64,
    pub hits: [u64; 6],
    pub chances: [u64; 6],
    #[serde(default)]
    pub win_hits: [u64; 6],
    #[serde(default)]
    pub win_chances: [u64; 6],
    #[serde(default)]
    pub loss_hits: [u64; 6],
    #[serde(default)]
    pub loss_chances: [u64; 6],
}
impl Totals {
    pub fn add(&mut self, other: &Self) {
        self.hands += other.hands;
        self.net_wins += other.net_wins;
        for index in 0..6 {
            self.hits[index] += other.hits[index];
            self.chances[index] += other.chances[index];
            self.win_hits[index] += other.win_hits[index];
            self.win_chances[index] += other.win_chances[index];
            self.loss_hits[index] += other.loss_hits[index];
            self.loss_chances[index] += other.loss_chances[index];
        }
    }
}
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Decision {
    pub street: usize,
    pub id: usize,
    pub action: Move,
    pub paid: i32,
    pub can_raise: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub totals: Totals,
    pub place: usize,
    pub finished: u64,
    pub squid: bool,
}

pub fn summarize(hand: &Hand, net: i32) -> Option<Totals> {
    let actions = hand.decisions.as_ref()?;
    let hero = hand.ids.iter().position(|&id| id == 0)?;
    let mut result = Totals {
        hands: 1,
        net_wins: u64::from(net > 0),
        ..Default::default()
    };
    result.chances[0] = 1;
    result.chances[1] = 1;
    let mut raises = 0;
    let mut aggressor = None;
    let mut flop_bet = false;
    let mut folded_pre = false;
    for choice in actions {
        let raise = matches!(choice.action, Move::Raise(_));
        if choice.street == 0 {
            if choice.id == 0 {
                if choice.paid > 0 {
                    result.hits[0] = 1;
                }
                if raise {
                    result.hits[1] = 1;
                }
                if raises == 1 && choice.can_raise {
                    result.chances[2] = 1;
                    result.hits[2] = u64::from(raise);
                }
                folded_pre |= matches!(choice.action, Move::Fold);
            }
            if raise {
                raises += 1;
                aggressor = Some(choice.id);
            }
        } else if choice.street == 1 {
            if choice.id == 0
                && aggressor == Some(0)
                && !flop_bet
                && choice.can_raise
                && result.chances[3] == 0
            {
                result.chances[3] = 1;
                result.hits[3] = u64::from(raise);
            }
            flop_bet |= raise;
        }
    }
    if !folded_pre && (hand.street > 0 || hand.showdown) {
        result.chances[4] = 1;
        if hand.showdown && hand.live[hero] {
            result.hits[4] = 1;
            result.chances[5] = 1;
            result.hits[5] = u64::from(hand.pots.iter().any(|pot| {
                !pot.refund
                    && pot
                        .shares
                        .iter()
                        .any(|&(seat, amount)| seat == hero && amount > 0)
            }));
        }
    }
    if net > 0 {
        result.win_hits = result.hits;
        result.win_chances = result.chances;
    }
    if net < 0 {
        result.loss_hits = result.hits;
        result.loss_chances = result.chances;
    }
    Some(result)
}
pub fn position(size: usize, button: usize, seat: usize, zh: bool) -> &'static str {
    let offset = (size + seat - button) % size;
    if size == 2 && offset == 0 {
        return if zh { "庄/小盲" } else { "BTN/SB" };
    }
    match offset {
        0 => {
            if zh {
                "庄家"
            } else {
                "BTN"
            }
        }
        1 if size > 2 => {
            if zh {
                "小盲"
            } else {
                "SB"
            }
        }
        1 | 2 => {
            if zh {
                "大盲"
            } else {
                "BB"
            }
        }
        _ if offset + 1 == size => "CO",
        _ if offset + 2 == size => "HJ",
        3 => "UTG",
        4 => "UTG+1",
        5 if size == 9 => "MP",
        _ => "LJ",
    }
}
