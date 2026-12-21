//! Public presentation for the Harbor table. No deck, RNG, unrevealed board or opponent pockets.
use super::*;
use crate::lan::{net::Snapshot, table::View};

pub(super) struct SeatView {
    // Physical chair in the scene, not a global player ID. Zero is the viewer.
    pub slot: usize,
    pub cards: Option<[u8; 2]>,
    pub name: String,
    pub role: String,
    pub note: (String, u32),
    pub chips: i32,
    pub live: bool,
    pub folding: bool,
    pub timer: Option<f32>,
    pub award: i32,
}
pub(super) struct TableFrame<'a> {
    pub seats: Vec<SeatView>,
    pub dealer: usize, // Index into seats, already rotated to the local camera.
    pub number: usize,
    pub title: &'static str,
    pub online: bool,
    pub duel: bool,
    pub bb: i32,
    pub ante: i32,
    pub pot: i32,
    pub board: &'a [u8],
    pub progress: [f32; 5],
    pub five: Option<[u8; 5]>,
    pub caption: String,
    pub hero_line: String,
    pub settled: bool,
    pub time: f32,
    pub age: f32,
    pub deal: Option<f32>,
    pub reveal: Option<f32>,
    pub collect: Option<f32>,
    pub push: Option<(usize, i32)>,
    pub zoom: f32,
}
fn surge(age: f32, length: f32, max: f32) -> f32 {
    max * (PI * (age / length).clamp(0., 1.)).sin()
}

// A smaller table is centered on the same set of illustrated chairs. Stable for the
// whole match, including busted seats. Opponents always follow clockwise player order.
fn chair(total: usize, offset: usize) -> usize {
    let ring: &[usize] = match total {
        2 => &[0, 4],
        3 => &[0, 3, 6],
        4 => &[0, 2, 4, 7],
        5 => &[0, 2, 3, 6, 7],
        6 => &[0, 1, 3, 4, 6, 8],
        7 => &[0, 1, 2, 4, 5, 7, 8],
        8 => &[0, 1, 2, 3, 4, 6, 7, 8],
        _ => &[0, 1, 2, 3, 4, 5, 6, 7, 8],
    };
    ring[offset]
}
impl<'a> TableFrame<'a> {
    pub fn solo(state: &'a Session) -> Self {
        let game = state.game();
        let h = &game.hand;
        let n = h.ids.len();
        let beat = state.beat;
        let settled = matches!(beat, Beat::Collect | Beat::Result);
        let seats = h
            .ids
            .iter()
            .enumerate()
            .map(|(seat, &id)| {
                let role = position(n, h.button, seat, id == 0);
                let acting = if id == 0 {
                    beat == Beat::Choice
                } else {
                    beat == Beat::Think && h.actor == seat
                };
                SeatView {
                    slot: if state.mode == Mode::Duel {
                        chair(2, seat)
                    } else {
                        id
                    },
                    cards: (id == 0 || state.revealed(seat)).then(|| h.hole[seat]),
                    name: if id == 0 {
                        "你".into()
                    } else {
                        name(state, seat).to_owned()
                    },
                    role: if id == 0 {
                        role.into()
                    } else {
                        format!("{} · {}", role, opponent_style(state, seat))
                    },
                    note: seat_note(state, seat),
                    chips: public_stack(state, seat),
                    live: h.live[seat],
                    folding: beat == Beat::Action && h.last.is_some_and(|last| last.0 == id),
                    timer: acting.then(|| {
                        if id == 0 {
                            1.
                        } else {
                            (1. - state.age / state.wait.max(0.01)).clamp(0., 1.)
                        }
                    }),
                    award: if settled { game.award(seat) } else { 0 },
                }
            })
            .collect();
        let five = if h.showdown && settled {
            h.main_winners.first().map(|&i| best_five(h, i).0)
        } else {
            None
        };
        let caption = if beat == Beat::Result && !h.main_winners.is_empty() {
            let winner = h.main_winners[0];
            if h.showdown {
                format!(
                    "{}    ·    {}",
                    if h.main_winners.len() > 1 {
                        "平分主池"
                    } else {
                        name(state, winner)
                    },
                    category(best_five(h, winner).1)
                )
            } else {
                format!("{}  赢得底池", name(state, winner))
            }
        } else {
            format!(
                "{}    ·    {} 人在局",
                stage(state.visible),
                h.live.iter().filter(|&&live| live).count()
            )
        };
        Self {
            seats,
            dealer: h.button,
            number: game.number,
            title: if state.mode == Mode::Tournament {
                "海港赛"
            } else {
                if state.mode == Mode::Duel && !state.career.final_duel {
                    "Vega 单挑"
                } else {
                    table_name(n)
                }
            },
            online: false,
            duel: state.mode == Mode::Duel,
            bb: h.bb,
            ante: h.ante,
            pot: if settled {
                game.settled_pot()
            } else {
                game.pot()
            },
            board: &h.board[..state.visible],
            progress: std::array::from_fn(|i| state.board_progress(i)),
            five,
            caption,
            hero_line: if beat == Beat::Result {
                format!("本手投入  {}", money(game.before[0] - game.behind(0)))
            } else if game.behind(0) == 0 {
                "ALL IN".into()
            } else {
                format!("本轮投入  {}", money(h.bets[0]))
            },
            settled,
            time: state.time,
            age: state.age,
            deal: (beat == Beat::Deal).then_some(state.age),
            reveal: (beat == Beat::Reveal).then_some(state.age),
            collect: (beat == Beat::Collect).then_some(state.age),
            push: h
                .last
                .filter(|_| beat == Beat::Action)
                .map(|(id, _, amount)| {
                    (
                        if state.mode == Mode::Duel {
                            chair(2, id)
                        } else {
                            id
                        },
                        amount,
                    )
                }),
            zoom: match beat {
                Beat::Reveal => surge(state.age, 1.02, 0.018),
                Beat::Board => surge(state.age, 0.86, 0.008),
                _ => 0.,
            },
        }
    }

    pub fn network(
        room: &'a Snapshot,
        t: &'a View,
        previous: Option<&View>,
        time: f32,
        age: f32,
    ) -> Option<Self> {
        let n = t.players.len();
        let me = room.you;
        if !(2..=9).contains(&n) || me >= n || room.aliases.len() != n || room.online.len() != n {
            return None;
        }
        let ids: Vec<_> = (0..n)
            .map(|offset| (me + offset) % n)
            .filter(|&id| t.players[id].in_hand)
            .collect();
        if ids.len() < 2 {
            return None;
        }
        let dealer = ids.iter().position(|&id| id == t.button)?;
        let slot = |id: usize| chair(n, (id + n - me) % n);
        let prior = previous.filter(|s| {
            s.number == t.number && s.players.len() == n && s.turn.checked_add(1) == Some(t.turn)
        });
        let reveal = t.done && t.showdown;
        let mut seats = Vec::with_capacity(ids.len());
        for (seat, &id) in ids.iter().enumerate() {
            let p = &t.players[id];
            let actor = t.actor == Some(id);
            let role = position(ids.len(), dealer, seat, id == me);
            let note = if !room.online[id] {
                ("离线".into(), RED)
            } else if actor {
                (format!("行动 {} 秒", room.seconds), GOLD)
            } else if !p.live {
                ("弃牌".into(), 0xa69d9a)
            } else if t.done && p.award > 0 {
                (format!("收 {}", money(p.award)), MINT)
            } else if !t.done && p.chips == 0 {
                ("全下".into(), RED)
            } else {
                (p.note.clone(), CREAM)
            };
            seats.push(SeatView {
                slot: slot(id),
                name: room.name(id),
                role: role.into(),
                note,
                chips: p.chips,
                live: p.live,
                cards: if id == me || (reveal && p.live) {
                    p.hole
                } else {
                    None
                },
                folding: !p.live && prior.is_some_and(|last| last.players[id].live),
                timer: actor.then_some((room.seconds as f32 / 45.).clamp(0., 1.)),
                award: if t.done { p.award } else { 0 },
            });
        }
        // Never reconstruct a Hand from half-known cards. Highlight only a disclosed winner.
        let five = if reveal && age >= 0.46 {
            <&[u8; 5]>::try_from(t.board.as_slice())
                .ok()
                .and_then(|board| {
                    seats
                        .iter()
                        .filter(|s| s.live && s.award > 0)
                        .filter_map(|s| s.cards)
                        .map(|hole| crate::broadcast::best_known(board, hole))
                        .max_by_key(|pair| pair.1)
                        .map(|pair| pair.0)
                })
        } else {
            None
        };
        let earlier = prior.map_or(t.board.len(), |p| p.board.len());
        let flip = earlier < t.board.len();
        let progress = std::array::from_fn(|i| {
            if i < earlier {
                1.
            } else {
                smooth((age - (i - earlier) as f32 * 0.085) / 0.38)
            }
        });
        let push = prior.and_then(|v| {
            let id = v.actor.filter(|&id| id < n)?;
            let amount = v.players[id].chips - t.players[id].chips;
            (amount > 0 && !t.done).then_some((slot(id), amount))
        });
        let hero = &t.players[me];
        let online_count = t.players.iter().filter(|p| p.live).count();
        let caption = if let Some(id) = t.champion {
            format!("冠军之夜    ·    {}  夺冠", room.name(id))
        } else if t.done {
            let mut won = t.players.iter().enumerate().filter(|(_, p)| p.award > 0);
            match (won.next(), won.next()) {
                (Some((id, p)), None) if reveal => format!("{}    ·    {}", room.name(id), p.note),
                (Some((id, _)), None) => format!("{}  赢得底池", room.name(id)),
                _ => "多人分池    ·    U 查看本手分配".into(),
            }
        } else {
            format!("{}    ·    {} 人在局", stage(t.board.len()), online_count)
        };
        let hero_line = if t.done {
            format!(
                "本手净变化  {}{}",
                if hero.net > 0 { "+" } else { "" },
                money(hero.net)
            )
        } else if t.actor == Some(me) {
            format!("轮到你    ·    {} 秒", room.seconds)
        } else if hero.chips == 0 {
            "ALL IN".into()
        } else {
            format!("本轮投入  {}", money(hero.bet))
        };
        let collect_start = if flip {
            0.79
        } else if reveal {
            0.54
        } else {
            0.
        };
        Some(Self {
            seats,
            dealer,
            number: t.number,
            title: match ids.len() {
                2 => "真人单挑",
                3 => "真人三强",
                _ => "真人决赛桌",
            },
            online: true,
            duel: false,
            bb: t.bb,
            ante: t.ante,
            pot: t.pot,
            board: &t.board,
            progress,
            five,
            caption,
            hero_line,
            settled: t.done,
            time,
            age,
            deal: (prior.is_none() && !t.done && t.board.is_empty() && age < 0.8)
                .then_some(age * 1.85),
            reveal: reveal.then_some(age * 1.35),
            collect: (t.done && age >= collect_start).then_some(age - collect_start),
            push,
            zoom: if reveal {
                surge(age, 1.02, 0.018)
            } else if flip {
                surge(age, 0.86, 0.008)
            } else {
                0.
            },
        })
    }
}
