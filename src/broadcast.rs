use crate::poker::{rank, AllIn, Hand, Tour};
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq)]
pub enum Shot {
    Opening,
    AllIn(AllIn),
    Explain,
    Recap,
    Reveal(Vec<usize>),
    Runout(usize),
    Compare(usize),
    Award(usize),
    Exit(Vec<(usize, usize)>),
    Advance(usize),
}
impl Shot {
    pub fn holds(&self) -> bool {
        matches!(self, Self::AllIn(_) | Self::Compare(_) | Self::Recap)
    }
    pub fn length(&self) -> f32 {
        match self {
            Self::Opening => 1.8,
            Self::AllIn(_) => 2.4,
            Self::Explain => 4.,
            Self::Recap => 3.,
            Self::Reveal(_) => 2.3,
            Self::Runout(_) => 1.05,
            Self::Compare(_) => 2.5,
            Self::Award(_) => 1.3,
            Self::Exit(_) => 2.5,
            Self::Advance(_) => 2.6,
        }
    }
}
#[derive(Default)]
pub struct Broadcast {
    pub shots: VecDeque<Shot>,
    pub elapsed: f32,
    pub think: f32,
    pub budget: f32,
    pub bet: Option<(usize, i32, f32)>,
}
impl Broadcast {
    pub fn next(&mut self) {
        self.shots.pop_front();
        self.elapsed = 0.;
    }
    pub fn reset_clock(&mut self, tour: &Tour) {
        let hand = tour.hand.as_ref().unwrap();
        let id = hand.ids[hand.actor];
        let pressure = (hand.due() as f32 / tour.chips[id].max(1) as f32).min(1.);
        self.budget = 0.50
            + ((id * 73 + tour.number * 29 + hand.street * 47) % 91) as f32 / 100.
            + pressure * 1.2;
        self.think = 0.;
    }
    pub fn complete(tour: &Tour) -> VecDeque<Shot> {
        let hand = tour.hand.as_ref().unwrap();
        let mut shots = VecDeque::new();
        if hand.showdown {
            for street in hand.street + 1..=3 {
                shots.push_back(Shot::Runout(street));
            }
            shots.push_back(Shot::Recap);
        } else {
            for (seat, &award) in hand.won.iter().enumerate() {
                if award > 0 {
                    shots.push_back(Shot::Award(seat));
                }
            }
        }
        let survivors = tour.chips.iter().filter(|&&chips| chips > 0).count();
        let starting = tour.before.iter().filter(|&&chips| chips > 0).count();
        let mut out: Vec<_> = (0..tour.chips.len())
            .filter(|&id| tour.before[id] > 0 && tour.chips[id] == 0)
            .collect();
        out.sort_by_key(|&id| (tour.before[id], id));
        let placements: Vec<_> = out
            .iter()
            .map(|&id| {
                (
                    id,
                    1 + survivors
                        + out
                            .iter()
                            .filter(|&&other| tour.before[other] > tour.before[id])
                            .count(),
                )
            })
            .collect();
        for group in placements.chunks(3) {
            shots.push_back(Shot::Exit(group.to_vec()));
        }
        if tour.chips[0] > 0 {
            for stage in [18, 9, 2, 1] {
                if starting > stage && survivors <= stage {
                    shots.push_back(Shot::Advance(stage));
                }
            }
        }
        shots
    }
}
pub fn best_five(hand: &Hand, seat: usize) -> ([u8; 5], u32) {
    best_known(&hand.board, hand.hole[seat])
}

/// Used at showdown by both local and network views. No private deal state needed.
pub fn best_known(board: &[u8; 5], hole: [u8; 2]) -> ([u8; 5], u32) {
    let seven = [
        board[0], board[1], board[2], board[3], board[4], hole[0], hole[1],
    ];
    let mut best = [0; 5];
    let mut highest = 0;
    let mut selected = [0u8; 5];
    for first in 0..7 {
        for second in first + 1..7 {
            let mut out = 0;
            for (index, &card) in seven.iter().enumerate() {
                if index != first && index != second {
                    selected[out] = card;
                    out += 1;
                }
            }
            let score = rank(&selected);
            if score > highest {
                highest = score;
                best = selected;
            }
        }
    }
    best.sort_by_key(|card| std::cmp::Reverse(card % 13));
    (best, highest)
}
pub fn settle_reason(winner: u32, rival: u32, zh: bool) -> String {
    let label = |english: &str, chinese: &str| {
        if zh {
            chinese.to_owned()
        } else {
            english.to_owned()
        }
    };
    if winner == rival {
        return label("Identical best five", "最佳五张相同，平分主池");
    }
    if winner >> 20 != rival >> 20 {
        return label("Higher hand category", "牌型胜出");
    }
    let kind = winner >> 20;
    let name = |value: u32| match value {
        14 => "A".into(),
        13 => "K".into(),
        12 => "Q".into(),
        11 => "J".into(),
        _ => value.to_string(),
    };
    for (index, shift) in [16, 12, 8, 4, 0].into_iter().enumerate() {
        let high = (winner >> shift) & 15;
        let low = (rival >> shift) & 15;
        if high == low {
            continue;
        }
        let detail = match (kind, index) {
            (1, 0) | (2, 0) | (2, 1) | (6, 1) => label("Pair", "对子"),
            (3, 0) | (6, 0) => label("Trips", "三条"),
            (7, 0) => label("Quads", "四条"),
            (4, _) | (8, _) | (5, _) | (0, _) => label("High card", "高张"),
            _ => label("Kicker", "踢脚牌"),
        };
        return format!("{detail}  {} > {}", name(high), name(low));
    }
    String::new()
}
pub const COUNTRIES: [&str; 27] = [
    "CHN", "FRA", "ITA", "NGR", "SWE", "GER", "JPN", "BRA", "IND", "NED", "KOR", "ESP", "ARG",
    "BEL", "IRL", "CHN", "DEN", "JPN", "BRA", "AUT", "FIN", "KOR", "GER", "GHA", "MEX", "FRA",
    "ITA",
];
pub fn seat_position(hand: &Hand, seat: usize) -> (i32, i32) {
    let hero = hand.ids.iter().position(|&id| id == 0).unwrap();
    let offset = (seat + hand.ids.len() - hero) % hand.ids.len();
    let angle =
        std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * offset as f32 / hand.ids.len() as f32;
    (
        (320. + 252. * angle.cos()).round() as i32,
        (208. + 110. * angle.sin()).round() as i32,
    )
}
