use serde::{Deserialize, Serialize};

pub const FIELD: usize = 27;
pub const STACK: i32 = 60000;
pub const CHIP: i32 = 100;
fn legacy_unit() -> i32 {
    1
}
pub fn small_blind(bb: i32) -> i32 {
    (bb / 2 / CHIP * CHIP).max(CHIP)
}
fn convert_stacks(stacks: &mut [i32]) {
    let original = stacks.to_vec();
    let total = original.iter().sum::<i32>();
    for stack in stacks.iter_mut().filter(|stack| **stack > 0) {
        *stack = (*stack / CHIP).max(1) * CHIP;
    }
    let mut difference = total - stacks.iter().sum::<i32>();
    while difference >= CHIP {
        let seat = (0..stacks.len())
            .filter(|&seat| original[seat] > 0)
            .max_by_key(|&seat| original[seat] - stacks[seat])
            .unwrap();
        stacks[seat] += CHIP;
        difference -= CHIP;
    }
    while difference <= -CHIP {
        let seat = (0..stacks.len())
            .filter(|&seat| stacks[seat] > CHIP)
            .max_by_key(|&seat| stacks[seat] - original[seat])
            .unwrap();
        stacks[seat] -= CHIP;
        difference += CHIP;
    }
}
fn split_share(pot: i32, seats: usize, index: usize, unit: i32) -> i32 {
    let count = pot / unit;
    unit * (count / seats as i32 + i32::from((index as i32) < count % seats as i32))
}
pub const BLINDS: &[i32] = &[
    400, 800, 1200, 2000, 3200, 5000, 8000, 12000, 20000, 32000, 50000, 80000, 120000, 200000,
    320000, 500000, 800000, 1620000,
];
pub const NAMES: [&str; FIELD] = [
    "YOU", "Vega", "Sable", "Rio", "Noor", "Alba", "Wolf", "Juno", "Cruz", "Jade", "Kai", "Rose",
    "Nico", "Axel", "Bea", "Luca", "Faye", "Miro", "Ari", "Otto", "Fern", "Cleo", "Ren", "Iris",
    "Sol", "Vale", "June",
];

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum TournamentEventKind {
    Elimination,
    Merge,
    Championship,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct TournamentEvent {
    pub hand: usize,
    pub kind: TournamentEventKind,
    pub players: Vec<usize>,
    pub from_tables: usize,
    pub to_tables: usize,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Dice(pub u64);
impl Dice {
    pub fn pick(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 32) as usize) % limit
    }
}

pub fn rank(cards: &[u8]) -> u32 {
    let mut counts = [0u8; 15];
    let mut suits = [0u16; 4];
    let mut mask = 0u16;
    for &card in cards {
        let value = card % 13 + 2;
        counts[value as usize] += 1;
        suits[(card / 13) as usize] |= 1 << value;
        mask |= 1 << value;
    }
    fn straight(mut mask: u16) -> u32 {
        if mask & (1 << 14) != 0 {
            mask |= 2;
        }
        (5..=14)
            .rev()
            .find(|high| mask >> (high - 4) & 31 == 31)
            .unwrap_or(0)
    }
    fn pack(kind: u32, ranks: impl IntoIterator<Item = u32>) -> u32 {
        let mut result = kind << 20;
        for (index, value) in ranks.into_iter().take(5).enumerate() {
            result |= value << (16 - index * 4);
        }
        result
    }
    let values = || (2..=14u32).rev();
    let group = |n: u8| values().filter(move |&value| counts[value as usize] >= n);
    let flush = suits.into_iter().find(|suit| suit.count_ones() >= 5);
    if let Some(high) = flush.map(straight).filter(|&high| high > 0) {
        return pack(8, [high]);
    }
    if let Some(quad) = group(4).next() {
        return pack(
            7,
            [quad, group(1).find(|&value| value != quad).unwrap_or(0)],
        );
    }
    let trips = group(3).next();
    if let Some(trip) = trips {
        if let Some(pair) = group(2).find(|&value| value != trip) {
            return pack(6, [trip, pair]);
        }
    }
    if let Some(flush) = flush {
        return pack(5, values().filter(|value| flush & (1 << value) != 0));
    }
    if straight(mask) > 0 {
        return pack(4, [straight(mask)]);
    }
    if let Some(trip) = trips {
        return pack(
            3,
            [trip]
                .into_iter()
                .chain(group(1).filter(|&value| value != trip).take(2)),
        );
    }
    let mut pair_iter = group(2);
    if let Some(high_pair) = pair_iter.next() {
        if let Some(low_pair) = pair_iter.next() {
            return pack(
                2,
                [
                    high_pair,
                    low_pair,
                    group(1)
                        .find(|&value| value != high_pair && value != low_pair)
                        .unwrap_or(0),
                ],
            );
        }
        return pack(
            1,
            [high_pair]
                .into_iter()
                .chain(group(1).filter(|&value| value != high_pair).take(3)),
        );
    }
    pack(0, group(1))
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Move {
    Fold,
    Call,
    Raise(i32),
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum AllInKind {
    Call,
    Raise,
    SmallBlind,
    BigBlind,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AllIn {
    pub seat: usize,
    pub kind: AllInKind,
    pub amount: i32,
    pub street: usize,
    pub total: i32,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Pot {
    pub eligible: Vec<usize>,
    pub shares: Vec<(usize, i32)>,
    pub refund: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Hand {
    #[serde(default = "legacy_unit")]
    pub chip_unit: i32,
    #[serde(default)]
    pub announcements: Vec<crate::dealer::Announcement>,
    #[serde(default)]
    pub decisions: Option<Vec<crate::stats::Decision>>,
    #[serde(default)]
    pub all_ins: Vec<AllIn>,
    #[serde(default)]
    pub pots: Vec<Pot>,
    pub ids: Vec<usize>,
    pub button: usize,
    pub hole: Vec<[u8; 2]>,
    pub board: [u8; 5],
    pub street: usize,
    pub actor: usize,
    pub bb: i32,
    pub live: Vec<bool>,
    pub paid: Vec<i32>,
    pub ante: i32,
    pub bets: Vec<i32>,
    pub price: i32,
    pub increment: i32,
    pub faced: Vec<i32>,
    pub pending: Vec<bool>,
    pub done: bool,
    pub showdown: bool,
    pub won: Vec<i32>,
    pub main_winners: Vec<usize>,
    pub fee: i32,
    pub debtor: Option<usize>,
    pub last: Option<(usize, Move, i32)>,
}
impl Hand {
    pub fn start(
        ids: Vec<usize>,
        button: usize,
        bb: i32,
        chips: &mut [i32],
        dice: &mut Dice,
    ) -> Self {
        let mut deck = std::array::from_fn(|i| i as u8);
        for end in (1..52).rev() {
            deck.swap(end, dice.pick(end + 1));
        }
        Self::start_with_deck(ids, button, bb, chips, deck)
    }
    // The blinds alone can trigger settlement, so inject the deck before posting them.
    pub(crate) fn start_with_deck(
        ids: Vec<usize>,
        button: usize,
        bb: i32,
        chips: &mut [i32],
        deck: [u8; 52],
    ) -> Self {
        let size = ids.len();
        let offset = size * 2;
        let mut hand = Self {
            chip_unit: CHIP,
            announcements: vec![],
            decisions: Some(Vec::new()),
            all_ins: vec![],
            pots: vec![],
            ids,
            button,
            hole: (0..size)
                .map(|seat| [deck[seat], deck[size + seat]])
                .collect(),
            board: [
                deck[offset + 1],
                deck[offset + 2],
                deck[offset + 3],
                deck[offset + 5],
                deck[offset + 7],
            ],
            street: 0,
            actor: 0,
            bb,
            live: vec![true; size],
            paid: vec![0; size],
            ante: 0,
            bets: vec![0; size],
            price: bb,
            increment: bb,
            faced: vec![-1; size],
            pending: vec![true; size],
            done: false,
            showdown: false,
            won: vec![0; size],
            main_winners: vec![],
            fee: 0,
            debtor: None,
            last: None,
        };
        let small = if size == 2 {
            button
        } else {
            (button + 1) % size
        };
        let big = (small + 1) % size;
        hand.pay(small, small_blind(bb), chips, true);
        hand.pay(big, bb, chips, true);
        if size == 2 {
            hand.price = hand.bets[big];
        }
        hand.ante = bb.min(chips[hand.ids[big]]);
        chips[hand.ids[big]] -= hand.ante;
        for (seat, kind, extra) in [
            (small, AllInKind::SmallBlind, 0),
            (big, AllInKind::BigBlind, hand.ante),
        ] {
            if chips[hand.ids[seat]] == 0 {
                hand.all_ins.push(AllIn {
                    seat,
                    kind,
                    amount: hand.bets[seat] + extra,
                    street: 0,
                    total: hand.bets[seat],
                });
            }
        }
        hand.advance(big, chips);
        hand
    }
    fn pay(&mut self, seat: usize, amount: i32, chips: &mut [i32], street: bool) {
        let id = self.ids[seat];
        let amount = amount.min(chips[id]);
        chips[id] -= amount;
        self.paid[seat] += amount;
        if street {
            self.bets[seat] += amount;
        }
    }
    pub fn visible(&self) -> usize {
        if self.showdown {
            5
        } else {
            [0, 3, 4, 5][self.street]
        }
    }
    pub fn remap_seats(&self, order: &[usize], ids: Vec<usize>) -> Self {
        assert_eq!(order.len(), self.ids.len());
        assert_eq!(ids.len(), self.ids.len());
        let mut old_to_new = vec![0; order.len()];
        for (new_seat, &old_seat) in order.iter().enumerate() {
            old_to_new[old_seat] = new_seat;
        }
        let new_ids=ids.clone();
        let global_to_new = |id: usize| {
            self.ids
                .iter()
                .position(|&seat_id| seat_id == id)
                .map(|old_seat| new_ids[old_to_new[old_seat]])
        };
        let mut remapped = self.clone();
        remapped.ids = ids;
        remapped.hole = order.iter().map(|&seat| self.hole[seat]).collect();
        remapped.live = order.iter().map(|&seat| self.live[seat]).collect();
        remapped.paid = order.iter().map(|&seat| self.paid[seat]).collect();
        remapped.bets = order.iter().map(|&seat| self.bets[seat]).collect();
        remapped.faced = order.iter().map(|&seat| self.faced[seat]).collect();
        remapped.pending = order.iter().map(|&seat| self.pending[seat]).collect();
        remapped.won = order.iter().map(|&seat| self.won[seat]).collect();
        remapped.button = old_to_new[self.button];
        remapped.actor = old_to_new[self.actor];
        remapped.all_ins = self
            .all_ins
            .iter()
            .map(|event| {
                let mut event = *event;
                event.seat = old_to_new[event.seat];
                event
            })
            .collect();
        remapped.announcements = self
            .announcements
            .iter()
            .map(|announcement| {
                let mut announcement = announcement.clone();
                announcement.seat = old_to_new[announcement.seat];
                announcement
            })
            .collect();
        remapped.decisions = self.decisions.as_ref().map(|decisions| {
            decisions
                .iter()
                .map(|decision| {
                    let mut decision = decision.clone();
                    if let Some(id) = global_to_new(decision.id) {
                        decision.id = id;
                    }
                    decision
                })
                .collect()
        });
        remapped.pots = self
            .pots
            .iter()
            .map(|pot| Pot {
                eligible: pot.eligible.iter().map(|&seat| old_to_new[seat]).collect(),
                shares: pot
                    .shares
                    .iter()
                    .map(|&(seat, amount)| (old_to_new[seat], amount))
                    .collect(),
                refund: pot.refund,
            })
            .collect();
        remapped.main_winners = self
            .main_winners
            .iter()
            .map(|&seat| old_to_new[seat])
            .collect();
        remapped.debtor = self.debtor.and_then(global_to_new);
        remapped.last = self.last.and_then(|(id, action, amount)| {
            global_to_new(id).map(|id| (id, action, amount))
        });
        remapped
    }
    pub fn due(&self) -> i32 {
        (self.price - self.bets[self.actor]).max(0)
    }
    pub fn max_bet(&self, chips: &[i32]) -> i32 {
        self.bets[self.actor] + chips[self.ids[self.actor]]
    }
    pub fn raise_target(&self, desired: i32, chips: &[i32]) -> i32 {
        let unit = self.chip_unit;
        ((desired + unit / 2) / unit * unit)
            .max(self.minimum())
            .min(self.max_bet(chips))
    }
    pub fn minimum(&self) -> i32 {
        if self.price < self.bb {
            self.bb
        } else {
            self.price + self.increment
        }
    }
    pub fn may_raise(&self, chips: &[i32]) -> bool {
        let seat = self.actor;
        !self.done
            && self.max_bet(chips) > self.price
            && (self.faced[seat] < 0 || self.price - self.faced[seat] >= self.increment)
            && self
                .ids
                .iter()
                .enumerate()
                .any(|(other, &id)| other != seat && self.live[other] && chips[id] > 0)
    }
    pub fn play(&mut self, action: Move, chips: &mut [i32]) -> bool {
        if self.done {
            return false;
        }
        let seat = self.actor;
        let before = self.bets[seat];
        let old_price = self.price;
        let can_raise = self.may_raise(chips);
        match action {
            Move::Fold => self.live[seat] = false,
            Move::Call => self.pay(seat, self.due(), chips, true),
            Move::Raise(target) => {
                let max = self.max_bet(chips);
                if !self.may_raise(chips)
                    || target % self.chip_unit != 0
                    || target > max
                    || target <= self.price
                    || (target < self.minimum() && target != max)
                {
                    return false;
                }
                self.pay(seat, target - before, chips, true);
                let increase = target - self.price;
                if increase >= self.increment {
                    self.increment = increase;
                }
                self.price = target;
                for other in 0..self.ids.len() {
                    if self.bets[other] < target {
                        self.pending[other] = true;
                    }
                }
            }
        }
        let added = self.bets[seat] - before;
        let mut line = crate::dealer::Announcement::action(self, action, added, old_price);
        if let Some(log) = &mut self.decisions {
            log.push(crate::stats::Decision {
                street: self.street,
                id: self.ids[seat],
                action,
                paid: added,
                can_raise,
            });
        }
        if added > 0 && chips[self.ids[seat]] == 0 {
            let kind = if matches!(action, Move::Raise(_)) {
                AllInKind::Raise
            } else {
                AllInKind::Call
            };
            self.all_ins.push(AllIn {
                seat,
                kind,
                amount: added,
                street: self.street,
                total: self.bets[seat],
            });
            line = crate::dealer::Announcement::all_in(*self.all_ins.last().unwrap());
        }
        self.announcements.push(line);
        self.last = Some((self.ids[seat], action, added));
        self.pending[seat] = false;
        self.faced[seat] = self.price;
        self.advance(seat, chips);
        true
    }
    fn advance(&mut self, mut after: usize, chips: &mut [i32]) {
        loop {
            if self.live.iter().filter(|&&live| live).count() == 1 {
                self.settle(chips);
                return;
            }
            let size = self.ids.len();
            let actionable = |seat: usize| self.live[seat] && chips[self.ids[seat]] > 0;
            let actors = (0..size).filter(|&seat| actionable(seat)).count();
            if actors == 1 && self.street == 0 {
                self.price = self.bets.iter().copied().max().unwrap();
            }
            if let Some(seat) = (1..=size).map(|step| (after + step) % size).find(|&seat| {
                actionable(seat)
                    && self.pending[seat]
                    && (actors > 1 || self.bets[seat] < self.price)
            }) {
                self.actor = seat;
                return;
            }
            if self.street == 3 || actors < 2 {
                self.showdown = true;
                self.settle(chips);
                return;
            }
            self.street += 1;
            self.bets.fill(0);
            self.price = 0;
            self.increment = self.bb;
            self.faced.fill(-1);
            self.pending.fill(true);
            after = self.button;
        }
    }
    fn settle(&mut self, chips: &mut [i32]) {
        let mut levels = self.paid.clone();
        levels.sort_unstable();
        levels.dedup();
        let scores: Vec<_> = self
            .hole
            .iter()
            .enumerate()
            .map(|(seat, hole)| {
                if !self.showdown || !self.live[seat] {
                    return 0;
                }
                let mut cards = self.board.to_vec();
                cards.extend(hole);
                rank(&cards)
            })
            .collect();
        let mut lower = 0;
        let mut amounts = Vec::new();
        for upper in levels.into_iter().filter(|&level| level > 0) {
            let involved: Vec<_> = (0..self.ids.len())
                .filter(|&seat| self.paid[seat] >= upper)
                .collect();
            let pot =
                (upper - lower) * involved.len() as i32 + if lower == 0 { self.ante } else { 0 };
            lower = upper;
            let mut eligible: Vec<_> = involved
                .iter()
                .copied()
                .filter(|&seat| self.live[seat])
                .collect();
            if eligible.is_empty() {
                eligible = (0..self.ids.len())
                    .filter(|&seat| self.live[seat])
                    .collect();
            }
            let best = eligible.iter().map(|&seat| scores[seat]).max().unwrap();
            let mut winners: Vec<_> = eligible
                .into_iter()
                .filter(|&seat| scores[seat] == best)
                .collect();
            winners.sort_by_key(|seat| (seat + self.ids.len() - self.button - 1) % self.ids.len());
            if self.main_winners.is_empty() {
                self.main_winners = winners.clone();
            }
            let eligible: Vec<_> = involved
                .iter()
                .copied()
                .filter(|&seat| self.live[seat])
                .collect();
            let refund = involved.len() == 1;
            if self
                .pots
                .last()
                .is_none_or(|pool| pool.eligible != eligible || pool.refund != refund)
            {
                self.pots.push(Pot {
                    eligible,
                    shares: winners.iter().map(|&seat| (seat, 0)).collect(),
                    refund,
                });
                amounts.push(0);
            }
            *amounts.last_mut().unwrap() += pot;
        }
        for (pool, pot) in self.pots.iter_mut().zip(amounts) {
            let count = pool.shares.len();
            for (index, (seat, award)) in pool.shares.iter_mut().enumerate() {
                let seat = *seat;
                let share = split_share(pot, count, index, self.chip_unit);
                *award = share;
                self.won[seat] += share;
                chips[self.ids[seat]] += share;
            }
        }
        self.done = true;
    }
    pub fn ai(&self, chips: &[i32], dice: &mut Dice) -> Move {
        crate::strategy::decide(self, chips, dice)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Table {
    pub ids: Vec<usize>,
    pub next_button: usize,
    pub marks: Vec<usize>,
    pub fee: i32,
}
impl Table {
    fn new(ids: Vec<usize>) -> Self {
        Self {
            next_button: ids[0],
            ids,
            marks: vec![],
            fee: 0,
        }
    }
    fn settle_squid(&mut self, hand: &mut Hand, chips: &mut [i32]) {
        if self.fee == 0 {
            self.fee = hand.bb;
        }
        if hand.main_winners.len() == 1 {
            let winner = hand.ids[hand.main_winners[0]];
            if !self.marks.contains(&winner) {
                self.marks.push(winner);
            }
        }
        if self.marks.len() + 1 != self.ids.len() {
            return;
        }
        let debtor = *self.ids.iter().find(|id| !self.marks.contains(id)).unwrap();
        let full = self.fee * self.marks.len() as i32;
        let paid = chips[debtor].min(full);
        chips[debtor] -= paid;
        hand.fee = paid;
        hand.debtor = Some(debtor);
        for (index, &id) in self.marks.iter().enumerate() {
            chips[id] += split_share(paid, self.marks.len(), index, hand.chip_unit);
        }
        self.marks.clear();
        self.fee = 0;
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Tour {
    #[serde(default)]
    pub stats: crate::stats::Totals,
    pub chips: Vec<i32>,
    pub tables: Vec<Table>,
    pub hand: Option<Hand>,
    pub number: usize,
    pub squid: bool,
    pub dice: Dice,
    pub finish: Option<usize>,
    pub before: Vec<i32>,
    #[serde(default)]
    pub places: [usize; FIELD],
    #[serde(default)]
    pub last_eliminated: Vec<usize>,
    #[serde(default)]
    pub last_merge: bool,
    #[serde(default)]
    pub events: Vec<TournamentEvent>,
}
impl Tour {
    pub fn new(squid: bool, seed: u64) -> Self {
        let mut tour = Self {
            stats: Default::default(),
            chips: vec![STACK; FIELD],
            tables: (0..3)
                .map(|table| Table::new((table * 9..table * 9 + 9).collect()))
                .collect(),
            hand: None,
            number: 0,
            squid,
            dice: Dice(seed),
            finish: None,
            before: vec![],
            places: [0; FIELD],
            last_eliminated: vec![],
            last_merge: false,
            events: vec![],
        };
        tour.next();
        tour
    }
    pub fn alive(&self) -> usize {
        self.chips.iter().filter(|&&stack| stack > 0).count()
    }
    pub fn heads_up_ready(&self) -> bool {
        self.alive() == 2 && self.chips[0] > 0
    }
    pub fn heads_up_opponent(&self) -> Option<usize> {
        self.heads_up_ready()
            .then(|| self.chips.iter().enumerate().position(|(id,&stack)| id != 0 && stack > 0))
            .flatten()
    }
    fn record_eliminations(&mut self, starting: &[i32]) -> Vec<usize> {
        let remaining = self.alive();
        let mut eliminated = vec![];
        for id in 0..FIELD {
            if starting.get(id).copied().unwrap_or(0) > 0
                && self.chips[id] == 0
                && self.places[id] == 0
            {
                let higher = (0..FIELD)
                    .filter(|&other| self.chips[other] == 0 && starting[other] > starting[id])
                    .count();
                self.places[id] = remaining + 1 + higher;
                eliminated.push(id);
            }
        }
        if remaining == 1 {
            if let Some(id) = self.chips.iter().position(|&stack| stack > 0) {
                self.places[id] = 1;
            }
        }
        eliminated
    }
    pub fn rank_order(&self) -> Vec<usize> {
        let mut order: Vec<_> = (0..FIELD).collect();
        order.sort_by_key(|&id| (std::cmp::Reverse(self.chips[id]), id));
        order
    }
    pub fn hero_table(&self) -> &Table {
        self.tables
            .iter()
            .find(|table| table.ids.contains(&0))
            .expect("hero table must exist")
    }
    pub fn level(&self) -> usize {
        ((self.number - 1) / 4).min(BLINDS.len() - 1)
    }
    fn balance(&mut self) {
        for table in &mut self.tables {
            let old = table.ids.clone();
            table.ids.retain(|&id| self.chips[id] > 0);
            if old != table.ids {
                table.marks.clear();
                table.fee = 0;
            }
        }
        self.tables.retain(|table| !table.ids.is_empty());
        let count = self
            .chips
            .iter()
            .filter(|&&stack| stack > 0)
            .count()
            .div_ceil(9);
        let mut moving = vec![];
        while self.tables.len() > count {
            moving.extend(self.tables.pop().unwrap().ids);
        }
        for id in moving {
            let table = self
                .tables
                .iter_mut()
                .min_by_key(|table| table.ids.len())
                .unwrap();
            table.ids.push(id);
            table.marks.clear();
            table.fee = 0;
        }
        loop {
            let smallest = (0..self.tables.len())
                .min_by_key(|&idx| self.tables[idx].ids.len())
                .unwrap();
            let largest = (0..self.tables.len())
                .max_by_key(|&idx| self.tables[idx].ids.len())
                .unwrap();
            if self.tables[largest].ids.len() <= self.tables[smallest].ids.len() + 1 {
                break;
            }
            let id = self.tables[largest].ids.pop().unwrap();
            self.tables[smallest].ids.push(id);
            for index in [smallest, largest] {
                self.tables[index].marks.clear();
                self.tables[index].fee = 0;
            }
        }
        let hero = self
            .tables
            .iter()
            .position(|table| table.ids.contains(&0))
            .unwrap();
        self.tables.swap(0, hero);
    }
    pub fn next(&mut self) {
        if self.finish.is_some() || self.hand.as_ref().is_some_and(|hand| !hand.done) {
            return;
        }
        let starting = self.chips.clone();
        let old_tables = self.tables.len();
        if self.hand.as_ref().is_some_and(|hand| hand.chip_unit == 1) {
            convert_stacks(&mut self.chips);
        }
        self.balance();
        self.last_merge = self.tables.len() < old_tables;
        self.before = self.chips.clone();
        self.number += 1;
        let bb = BLINDS[self.level()];
        for index in (0..self.tables.len()).rev() {
            let table = &mut self.tables[index];
            let button = table
                .ids
                .iter()
                .position(|&id| id == table.next_button)
                .unwrap_or(0);
            let mut hand = Hand::start(
                table.ids.clone(),
                button,
                bb,
                &mut self.chips,
                &mut self.dice,
            );
            if index == 0 {
                self.hand = Some(hand);
            } else {
                while !hand.done {
                    let action = hand.ai(&self.chips, &mut self.dice);
                    assert!(hand.play(action, &mut self.chips));
                }
                if self.squid {
                    table.settle_squid(&mut hand, &mut self.chips);
                }
                Self::button_after(table, &hand, &self.chips);
            }
        }
        self.last_eliminated = self.record_eliminations(&starting);
        if !self.last_eliminated.is_empty() {
            self.events.push(TournamentEvent {
                hand: self.number,
                kind: TournamentEventKind::Elimination,
                players: self.last_eliminated.clone(),
                from_tables: self.tables.len(),
                to_tables: self.tables.len(),
            });
        }
        if self.last_merge {
            self.events.push(TournamentEvent {
                hand: self.number,
                kind: TournamentEventKind::Merge,
                players: vec![],
                from_tables: old_tables,
                to_tables: self.tables.len(),
            });
        }
        if self.hand.as_ref().unwrap().done {
            self.complete();
        }
    }
    fn button_after(table: &mut Table, hand: &Hand, chips: &[i32]) {
        if let Some(id) = (1..=hand.ids.len())
            .map(|step| hand.ids[(hand.button + step) % hand.ids.len()])
            .find(|&id| chips[id] > 0)
        {
            table.next_button = id;
        }
    }
    pub fn play(&mut self, action: Move) -> bool {
        let hand = self.hand.as_mut().unwrap();
        if !hand.play(action, &mut self.chips) {
            return false;
        }
        if hand.done {
            self.complete();
        }
        true
    }
    fn complete(&mut self) {
        let hand = self.hand.as_mut().unwrap();
        if self.squid {
            self.tables[0].settle_squid(hand, &mut self.chips);
        }
        Self::button_after(&mut self.tables[0], hand, &self.chips);
        if let Some(result) = crate::stats::summarize(hand, self.chips[0] - self.before[0]) {
            self.stats.add(&result);
        }
        let alive = self.chips.iter().filter(|&&stack| stack > 0).count();
        self.last_eliminated = self.record_eliminations(&self.before.clone());
        if !self.last_eliminated.is_empty() {
            self.events.push(TournamentEvent {
                hand: self.number,
                kind: TournamentEventKind::Elimination,
                players: self.last_eliminated.clone(),
                from_tables: self.tables.len(),
                to_tables: self.tables.len(),
            });
        }
        if self.chips[0] == 0 {
            self.finish = Some(
                1 + alive
                    + (1..FIELD)
                        .filter(|&id| self.chips[id] == 0 && self.before[id] > self.before[0])
                        .count(),
            );
        } else if alive == 1 {
            self.finish = Some(1);
        }
    }
}
