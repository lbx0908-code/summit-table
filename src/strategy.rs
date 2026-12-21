use crate::poker::{rank, Dice, Hand, Move};

fn starting_value(hole: [u8; 2]) -> i32 {
    let first = (hole[0] % 13 + 2) as i32;
    let second = (hole[1] % 13 + 2) as i32;
    let high = first.max(second);
    let low = first.min(second);
    if high == low {
        return 50 + high * 3;
    }
    let suited = hole[0] / 13 == hole[1] / 13;
    let gap = high - low;
    3 * high
        + 2 * low
        + if suited { 8 } else { 0 }
        + if gap == 1 {
            5
        } else if gap == 2 {
            2
        } else {
            0
        }
        + if high == 14 && suited && low <= 5 {
            5
        } else {
            0
        }
}

#[derive(Clone, Copy, Default)]
struct Range {
    minimum: i32,
    post_board: usize,
    pressure: usize,
}
impl Range {
    fn weight(self, hole: [u8; 2], board: &[u8]) -> u32 {
        let delta = starting_value(hole) - self.minimum;
        let pre = if delta >= 0 {
            100
        } else if delta >= -8 {
            24
        } else if delta >= -16 {
            7
        } else {
            1
        };
        if self.pressure == 0 {
            return pre;
        }
        let known = &board[..self.post_board];
        let mut cards = [0; 7];
        cards[..2].copy_from_slice(&hole);
        cards[2..2 + known.len()].copy_from_slice(known);
        let strength = rank(&cards[..2 + known.len()]);
        let shared = rank(known);
        let made = strength >> 20;
        let board_kind = shared >> 20;
        let highest = known.iter().map(|card| card % 13).max().unwrap_or(0);
        let top_pair = hole.iter().any(|card| card % 13 == highest)
            || (hole[0] % 13 == hole[1] % 13 && hole[0] % 13 > highest);
        let improvement = made > board_kind;
        let mut suits = [0; 4];
        let mut mask = 0u16;
        for &card in &cards[..2 + known.len()] {
            suits[(card / 13) as usize] += 1;
            mask |= 1 << (card % 13 + 1);
        }
        if mask & (1 << 13) != 0 {
            mask |= 1;
        }
        let draw = known.len() < 5
            && (hole.iter().any(|card| suits[(card / 13) as usize] == 4)
                || (0..=9).any(|offset| ((mask >> offset) & 31).count_ones() == 4));
        let post = if improvement && (made >= 2 || top_pair) {
            100
        } else if improvement {
            if self.pressure >= 2 {
                24
            } else {
                68
            }
        } else if draw {
            if self.pressure >= 2 {
                24
            } else {
                51
            }
        } else if self.pressure >= 2 {
            4
        } else {
            14
        };
        (pre * post / 100).max(1)
    }
}

fn draw(deck: &mut [u8; 52], left: &mut usize, dice: &mut Dice) -> u8 {
    let pick = dice.pick(*left);
    *left -= 1;
    deck.swap(pick, *left);
    deck[*left]
}

fn ranges(hand: &Hand) -> Vec<Range> {
    let mut result = vec![Range::default(); hand.ids.len()];
    let mut raises = 0;
    for decision in hand.decisions.as_deref().unwrap_or(&[]) {
        let Some(seat) = hand.ids.iter().position(|&id| id == decision.id) else {
            continue;
        };
        let range = &mut result[seat];
        let aggression = matches!(decision.action, Move::Raise(_));
        if decision.street == 0 {
            if aggression {
                raises += 1;
            }
            let minimum = if aggression {
                match raises {
                    1 => 58,
                    2 => 72,
                    _ => 79,
                }
            } else if decision.paid > 0 {
                if raises > 0 {
                    59
                } else {
                    51
                }
            } else {
                0
            };
            let early = (seat + hand.ids.len() - hand.button) % hand.ids.len();
            let position_bonus = i32::from((3..=4).contains(&early) && hand.ids.len() >= 7) * 4;
            range.minimum = range.minimum.max(minimum + position_bonus);
        } else if aggression || decision.paid > 0 {
            range.post_board = [0, 3, 4, 5][decision.street];
            range.pressure = if aggression || decision.paid >= hand.bb * 4 {
                2
            } else {
                1
            };
        }
    }
    for event in &hand.all_ins {
        if event.street == 0 && event.amount >= 8 * hand.bb {
            result[event.seat].minimum = result[event.seat]
                .minimum
                .max(if event.amount >= 22 * hand.bb { 77 } else { 65 });
        }
    }
    result
}

struct Layer {
    amount: i32,
    seats: Vec<usize>,
}
fn contest(hand: &Hand, cost: i32) -> Vec<Layer> {
    let hero = hand.actor;
    let cap = hand.paid[hero] + cost;
    let mut levels: Vec<_> = hand
        .paid
        .iter()
        .map(|&paid| paid.min(cap))
        .chain([cap])
        .filter(|&paid| paid > 0)
        .collect();
    levels.sort_unstable();
    levels.dedup();
    let mut lower = 0;
    let mut layers: Vec<Layer> = vec![];
    for upper in levels {
        let mut count = 1;
        let mut seats = vec![];
        for seat in 0..hand.ids.len() {
            if seat != hero && hand.paid[seat] >= upper {
                count += 1;
                if hand.live[seat] {
                    seats.push(seat);
                }
            }
        }
        let amount = (upper - lower) * count + if lower == 0 { hand.ante } else { 0 };
        lower = upper;
        if layers.last().is_some_and(|layer| layer.seats == seats) {
            layers.last_mut().unwrap().amount += amount;
        } else {
            layers.push(Layer { amount, seats });
        }
    }
    layers
}

fn equity(hand: &Hand, cost: i32, trials: usize, dice: &mut Dice) -> (f64, i32) {
    let board = &hand.board[..hand.visible()];
    let hero = hand.hole[hand.actor];
    let ranges = ranges(hand);
    let opponents: Vec<_> = (0..hand.ids.len())
        .filter(|&seat| seat != hand.actor && hand.live[seat])
        .collect();
    let mut deck = [0; 52];
    let mut size = 0;
    for card in 0..52 {
        if !board.contains(&card) && !hero.contains(&card) {
            deck[size] = card;
            size += 1;
        }
    }
    let mut layers = contest(hand, cost);
    let pot = layers.iter().map(|layer| layer.amount).sum::<i32>();
    if cost == 0 {
        layers = vec![Layer {
            amount: pot.max(1),
            seats: opponents.clone(),
        }];
    }
    if hand.street == 3 && opponents.len() == 1 && cost > 0 {
        let villain = opponents[0];
        let mut cards = [0; 7];
        cards[..5].copy_from_slice(board);
        cards[5..].copy_from_slice(&hero);
        let own = rank(&cards);
        let mut points = 0.;
        let mut weights = 0.;
        for first in 0..size {
            for second in first + 1..size {
                let pair = [deck[first], deck[second]];
                cards[5..].copy_from_slice(&pair);
                let weight = ranges[villain].weight(pair, board) as f64;
                let other = rank(&cards);
                let share = if own > other {
                    1.
                } else if own == other {
                    0.5
                } else {
                    0.
                };
                let chips: f64 = layers
                    .iter()
                    .map(|layer| {
                        layer.amount as f64 * if layer.seats.is_empty() { 1. } else { share }
                    })
                    .sum();
                points += weight * chips;
                weights += weight;
            }
        }
        return (points / (weights * pot.max(1) as f64), pot);
    }
    let mut earned = 0.;
    for _ in 0..trials {
        let mut sample = deck;
        let mut left = size;
        let mut pockets = [[0; 2]; 9];
        for &seat in &opponents {
            let mut chosen = [0; 2];
            let mut fallback = [0; 2];
            let mut weight_sum = 0usize;
            for attempt in 0..32 {
                let first = dice.pick(left);
                let second = (first + 1 + dice.pick(left - 1)) % left;
                let hole = [sample[first], sample[second]];
                let weight = ranges[seat].weight(hole, board) as usize;
                weight_sum += weight;
                if dice.pick(weight_sum) < weight {
                    fallback = [first, second];
                }
                let accepted = dice.pick(100) < weight;
                if accepted || attempt == 31 {
                    let [first, second] = if accepted { [first, second] } else { fallback };
                    chosen = [sample[first], sample[second]];
                    for pick in [first.max(second), first.min(second)] {
                        left -= 1;
                        sample.swap(pick, left);
                    }
                    break;
                }
            }
            pockets[seat] = chosen;
        }
        let mut cards = [0; 7];
        cards[..board.len()].copy_from_slice(board);
        for slot in &mut cards[board.len()..5] {
            *slot = draw(&mut sample, &mut left, dice);
        }
        cards[5..].copy_from_slice(&hero);
        let own = rank(&cards);
        let mut scores = [0; 9];
        for &seat in &opponents {
            cards[5..].copy_from_slice(&pockets[seat]);
            scores[seat] = rank(&cards);
        }
        for layer in &layers {
            if !layer.seats.iter().any(|&seat| scores[seat] > own) {
                let tied = layer
                    .seats
                    .iter()
                    .filter(|&&seat| scores[seat] == own)
                    .count()
                    + 1;
                earned += layer.amount as f64 / tied as f64;
            }
        }
    }
    (earned / (trials as f64 * pot.max(1) as f64), pot)
}

pub fn style(id: usize) -> &'static str {
    match id % 3 {
        0 => "稳健",
        1 => "均衡",
        _ => "激进",
    }
}

pub fn decide(hand: &Hand, chips: &[i32], dice: &mut Dice) -> Move {
    let seat = hand.actor;
    let stack = chips[hand.ids[seat]];
    let cost = hand.due().min(stack);
    let invested: Vec<_> = hand
        .decisions
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter(|action| action.street == 0 && action.paid > 0)
        .map(|action| action.id)
        .collect();
    let callers = hand
        .ids
        .iter()
        .enumerate()
        .filter(|&(other, id)| other != seat && hand.live[other] && invested.contains(id))
        .count();
    let live = hand.live.iter().filter(|&&live| live).count();
    let pre = hand.street == 0;
    let value = starting_value(hand.hole[seat]);
    let offset = (seat + hand.ids.len() - hand.button) % hand.ids.len();
    let late = offset == 0 || offset + 1 == hand.ids.len() || hand.ids.len() <= 3;
    let early = hand.ids.len() > 5 && (3..=4).contains(&offset);
    let deep = stack > 12 * hand.bb;
    let large = cost > 0 && (cost >= stack / 2 || cost >= 8 * hand.bb);
    let raised_pre = hand.price > hand.bb;
    let loose = hand.ids[seat] % 3;
    if pre {
        let minimum = if !raised_pre {
            (if early {
                64
            } else if late {
                46
            } else {
                56
            }) + callers.min(3) as i32 * 3
        } else if large {
            if live > 2 {
                75
            } else if stack > 3 * cost && callers <= 1 {
                60
            } else {
                67
            }
        } else {
            (if late { 59 } else { 63 }) + callers.saturating_sub(1).min(3) as i32 * 3
        };
        let steal = late
            && callers == 0
            && !raised_pre
            && !large
            && value >= 38
            && dice.pick(100) < [17, 30, 43][loose];
        if cost > 0 && value < minimum && !steal && (deep || cost >= stack / 4 || value < 48) {
            return Move::Fold;
        }
        if !raised_pre
            && !large
            && hand.may_raise(chips)
            && (steal || value >= minimum + if callers > 0 { 5 } else { 0 })
        {
            let size = if !deep && value >= 66 && stack <= 10 * hand.bb {
                hand.max_bet(chips)
            } else {
                hand.bb * ([4, 5, 6][dice.pick(3)] + callers as i32 * 2) / 2
            };
            return Move::Raise(hand.raise_target(size, chips));
        }
        if cost == 0 && value < 65 {
            return Move::Call;
        }
    }
    let trials = if large {
        144
    } else if cost > 0 {
        64
    } else {
        36
    };
    let (share, pot) = equity(hand, cost, trials, dice);
    let required = cost as f64 / pot.max(1) as f64;
    let exposed = cost as f64 / stack.max(1) as f64;
    let risk = (if live > 2 { 0.022 } else { 0.004 }) + exposed * 0.055;
    let locked =
        hand.street == 3 && rank(&hand.board) >> 20 == 8 && rank(&hand.board) & 0xf0000 == 14 << 16;
    let hole = hand.hole[seat];
    let board = &hand.board[..hand.visible()];
    let mut mask = 0u16;
    let mut suits = [0; 4];
    for &card in board.iter().chain(hole.iter()) {
        mask |= 1 << (card % 13 + 1);
        suits[(card / 13) as usize] += 1;
    }
    if mask & (1 << 13) != 0 {
        mask |= 1;
    }
    let suit_draw = hole.iter().any(|card| suits[(card / 13) as usize] == 4);
    let connected = (0..=9).any(|offset| {
        let window = 31 << offset;
        (mask & window).count_ones() == 4
            && hole.iter().any(|card| {
                !board.iter().any(|shared| shared % 13 == card % 13)
                    && window & (1 << (card % 13 + 1)) != 0
            })
    });
    let draw = !pre && hand.street < 3 && (suit_draw || connected);
    let blocker = hole.iter().any(|card| {
        card % 13 == 12
            && board
                .iter()
                .filter(|shared| *shared / 13 == card / 13)
                .count()
                >= 3
    });
    let opponents_can_fold = (0..hand.ids.len())
        .filter(|&other| other != seat && hand.live[other])
        .all(|other| chips[hand.ids[other]] > 0);
    let can_raise = hand.may_raise(chips);
    let semi_raise = draw
        && can_raise
        && opponents_can_fold
        && live == 2
        && cost > 0
        && !large
        && share >= required + 0.04
        && share < 0.57
        && dice.pick(100) < [12, 21, 30][loose];
    if cost > 0 && !locked && share < required + risk && !semi_raise {
        return Move::Fold;
    }
    let value_threshold = if large {
        0.73
    } else if live > 2 {
        0.59
    } else {
        0.55
    };
    let checked_to = hand
        .decisions
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .any(|action| {
            action.street == hand.street
                && action.id != hand.ids[seat]
                && matches!(action.action, Move::Call)
                && action.paid == 0
        });
    let can_probe = late || checked_to;
    let frequency = if draw {
        [29, 43, 58][loose]
    } else if blocker {
        [22, 34, 48][loose]
    } else {
        [12, 21, 31][loose]
    };
    let bluff = !pre
        && cost == 0
        && opponents_can_fold
        && (live == 2 || live == 3 && draw)
        && (draw || can_probe && (blocker || share > 0.12))
        && share < value_threshold
        && dice.pick(100) < if live == 3 { frequency / 2 } else { frequency };
    if can_raise && !locked && (share > value_threshold || bluff || semi_raise) {
        let size = if hand.street == 3 && live == 2 && (blocker || share > 0.83) {
            [0.75, 1.0, 1.25][dice.pick(3)]
        } else if live > 2 {
            [0.33, 0.42, 0.60][dice.pick(3)]
        } else {
            [0.35, 0.60, 0.85][dice.pick(3)]
        };
        let increment = if pre {
            (hand.price * 2).max(hand.bb * 2)
        } else {
            ((pot as f64 * size) as i32).max(hand.bb)
        };
        let target = hand.raise_target(hand.price + increment, chips);
        return Move::Raise(target);
    }
    Move::Call
}
