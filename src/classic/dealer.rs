use crate::classic::poker::{AllIn, AllInKind, Hand, Move};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Verb {
    Fold,
    Check,
    Call,
    Bet,
    Raise,
    ThreeBet,
    AllIn,
    AllInCall,
    SmallBlind,
    BigBlind,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Announcement {
    pub seat: usize,
    pub street: usize,
    pub verb: Verb,
    pub amount: i32,
}
impl Announcement {
    pub fn all_in(event: AllIn) -> Self {
        let verb = match event.kind {
            AllInKind::Call => Verb::AllInCall,
            AllInKind::Raise => Verb::AllIn,
            AllInKind::SmallBlind => Verb::SmallBlind,
            AllInKind::BigBlind => Verb::BigBlind,
        };
        Self {
            seat: event.seat,
            street: event.street,
            verb,
            amount: event.amount,
        }
    }
    pub fn action(hand: &Hand, action: Move, paid: i32, old_price: i32) -> Self {
        let verb = match action {
            Move::Fold => Verb::Fold,
            Move::Call if paid == 0 => Verb::Check,
            Move::Call => Verb::Call,
            Move::Raise(_) if old_price == 0 => Verb::Bet,
            Move::Raise(_)
                if hand.street == 0
                    && hand
                        .decisions
                        .as_deref()
                        .unwrap_or(&[])
                        .iter()
                        .filter(|d| d.street == 0 && matches!(d.action, Move::Raise(_)))
                        .count()
                        == 1 =>
            {
                Verb::ThreeBet
            }
            Move::Raise(_) => Verb::Raise,
        };
        Self {
            seat: hand.actor,
            street: hand.street,
            verb,
            amount: match action {
                Move::Raise(target) => target,
                _ => paid,
            },
        }
    }
    pub fn label(self, zh: bool) -> String {
        let text = if zh {
            [
                "弃牌",
                "过牌",
                "跟注",
                "下注",
                "加注至",
                "3-BET 至",
                "全下",
                "全下跟注",
                "小盲全下",
                "大盲全下",
            ]
        } else {
            [
                "FOLD",
                "CHECK",
                "CALL",
                "BET",
                "RAISE TO",
                "3-BET TO",
                "ALL IN",
                "ALL-IN CALL",
                "SB ALL IN",
                "BB ALL IN",
            ]
        };
        if self.amount > 0 {
            format!(
                "{} {}",
                text[self.verb as usize],
                crate::classic::screen::money(self.amount)
            )
        } else {
            text[self.verb as usize].into()
        }
    }
}
