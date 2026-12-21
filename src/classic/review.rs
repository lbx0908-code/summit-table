use super::*;
use crate::classic::{
    broadcast::best_five,
    stats::{position, Totals},
};

fn percent(hits: u64, chances: u64) -> String {
    if chances == 0 {
        "—".into()
    } else {
        format!("{:.1}%", 100. * hits as f64 / chances as f64)
    }
}
fn date_utc(timestamp: u64) -> String {
    let days = (timestamp / 86400) as i64 + 719468;
    let era = days / 146097;
    let day = days % 146097;
    let year = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let ordinal = day - (365 * year + year / 4 - year / 100);
    let month = (5 * ordinal + 2) / 153;
    format!(
        "{:04}-{:02}-{:02}",
        year + era * 400 + i64::from(month >= 10),
        if month < 10 { month + 3 } else { month - 9 },
        ordinal - (153 * month + 2) / 5 + 1
    )
}
impl Canvas {
    pub(super) fn review(&mut self, profile: &Profile, view: &View) {
        let tr = |en, zh| view.text(en, zh);
        self.header(view, tr("PLAYER STATISTICS", "个人数据复盘"));
        let tabs = [
            tr("Current", "本场"),
            tr("Career", "累计"),
            tr("By finish", "胜负对照"),
            tr("History", "逐场历史"),
        ];
        for (index, title) in tabs.iter().enumerate() {
            let x = 16 + index as i32 * 153;
            self.rect(
                x as f32,
                54.,
                148.,
                32.,
                if index == view.stats_tab { GOLD } else { PANEL },
            );
            self.center(
                x + 74,
                59,
                title,
                16,
                if index == view.stats_tab {
                    NIGHT
                } else {
                    IVORY
                },
            );
        }
        let mut total = Totals::default();
        let mut podium = Totals::default();
        let mut rest = Totals::default();
        let mut placed = 0;
        for entry in &profile.history {
            total.add(&entry.totals);
            if entry.place <= 3 {
                podium.add(&entry.totals);
                placed += 1;
            } else {
                rest.add(&entry.totals);
            }
        }
        let current = profile
            .tour
            .as_ref()
            .or(profile.final_replay.as_ref())
            .map(|tour| tour.stats.clone())
            .unwrap_or_else(|| {
                profile
                    .history
                    .last()
                    .map(|entry| entry.totals.clone())
                    .unwrap_or_default()
            });
        let entry = profile.history.iter().rev().nth(view.stats_offset);
        let selected = match view.stats_tab {
            0 => &current,
            3 => entry.map(|item| &item.totals).unwrap_or(&total),
            _ => &total,
        };
        let hand_groups = view.stats_tab == 2 && view.hand_groups;
        if hand_groups {
            podium.hits = total.win_hits;
            podium.chances = total.win_chances;
            rest.hits = total.loss_hits;
            rest.chances = total.loss_chances;
        }
        let header = match view.stats_tab {
            0 => {
                if let Some(tour) = &profile.tour {
                    format!(
                        "{} · {} {:02}",
                        tr("In play", "进行中"),
                        tr("Hand", "手牌"),
                        tour.number
                    )
                } else {
                    tr("Last tournament", "最近一场").into()
                }
            }
            1 => format!(
                "{} {}  ·  {} {}",
                tr("Finished", "已完成比赛"),
                profile.history.len(),
                tr("Podiums", "前三名"),
                placed
            ),
            2 if hand_groups => tr(
                "By net chips per hand · ↑ ↓ switch grouping",
                "按每手筹码净输赢分组 · ↑ ↓ 切换对照",
            )
            .into(),
            2 => format!(
                "{} {}   /   {} {}",
                tr("Top 3", "前三名场次"),
                placed,
                tr("Other finishes", "其余名次场次"),
                profile.history.len() - placed
            ),
            _ => entry
                .map(|item| {
                    format!(
                        "{}  ·  #{:02}  ·  {}  ·  {} {}/{}",
                        date_utc(item.finished),
                        item.place,
                        if item.squid {
                            tr("Squid", "鱿鱼局")
                        } else {
                            tr("Classic", "常规赛")
                        },
                        tr("Record", "记录"),
                        profile.history.len() - view.stats_offset,
                        profile.history.len()
                    )
                })
                .unwrap_or_else(|| tr("No finished tournaments", "尚无已结束比赛").into()),
        };
        self.label(22, 96, &header, 18, GOLD);
        let sample = format!(
            "{} {}   ·   {} {}",
            tr("Hands", "记录手数"),
            selected.hands,
            tr("Net-winning hands", "净赢手数"),
            selected.net_wins
        );
        self.label(22, 128, &sample, 15, MUTE);
        let labels = [
            tr("VPIP", "主动入池率"),
            tr("Preflop raise", "翻前加注率"),
            tr("3-bet", "翻前再加注率"),
            tr("Flop continuation bet", "翻牌持续下注率"),
            tr("Went to showdown", "见摊牌率"),
            tr("Won at showdown", "摊牌胜率"),
        ];
        let descriptions = [
            tr(
                "Voluntary preflop investment / hands dealt",
                "翻前主动投入筹码 / 已记录手数",
            ),
            tr(
                "Raised preflop / hands dealt",
                "翻前至少加注一次 / 已记录手数",
            ),
            tr(
                "Reraises / legal chances facing one raise",
                "翻前再加注 / 面对一次加注且能再加注",
            ),
            tr(
                "Flop c-bets / chances as last preflop raiser",
                "翻牌率先下注 / 翻前最后加注者的持续下注机会",
            ),
            tr("Showdowns / flops seen", "进入摊牌 / 见到翻牌"),
            tr(
                "Won or shared a pot / showdowns",
                "赢得或平分主池、边池 / 摊牌次数",
            ),
        ];
        let codes = ["VPIP", "PFR", "3BET", "CBET", "WTSD", "W$SD"];
        self.right(
            608,
            150,
            if view.stats_detail {
                tr("Definition", "计算口径")
            } else if hand_groups {
                tr(
                    "Net wins              Net losses",
                    "净赢手牌                净输手牌",
                )
            } else if view.stats_tab == 2 {
                tr(
                    "Top 3              Other finishes",
                    "前三名赛事             其余赛事",
                )
            } else {
                tr(
                    "Rate           Count / chances",
                    "比率          次数 / 机会",
                )
            },
            14,
            MUTE,
        );
        for index in 0..6 {
            let y = 176 + index as i32 * 38;
            self.rect(
                16.,
                y as f32,
                608.,
                34.,
                if index % 2 == 0 { DEEP } else { PANEL },
            );
            self.label(25, y + 6, codes[index], 15, GOLD);
            if view.stats_detail {
                self.label(94, y + 6, descriptions[index], 15, IVORY);
                continue;
            }
            self.label(94, y + 6, labels[index], 16, IVORY);
            if view.stats_tab == 2 {
                self.right(
                    451,
                    y + 6,
                    &percent(podium.hits[index], podium.chances[index]),
                    17,
                    BLUE_INK,
                );
                self.right(
                    606,
                    y + 6,
                    &percent(rest.hits[index], rest.chances[index]),
                    17,
                    IVORY,
                );
            } else {
                self.right(
                    453,
                    y + 5,
                    &percent(selected.hits[index], selected.chances[index]),
                    18,
                    BLUE_INK,
                );
                self.right(
                    608,
                    y + 6,
                    &format!("{} / {}", selected.hits[index], selected.chances[index]),
                    16,
                    MUTE,
                );
            }
        }
        self.label(
            22,
            411,
            if view.stats_tab == 2 {
                tr(
                    "↑ ↓ Switch between finishes and net-winning / losing hands.",
                    "↑ ↓ 切换名次对照与净输赢手牌对照。持平手不纳入输赢组。",
                )
            } else {
                tr(
                    "A dash means there has been no opportunity.",
                    "— 表示还没有遇到该项机会。",
                )
            },
            14,
            MUTE,
        );
        self.label(
            22,
            449,
            tr(
                "← → Tabs   A Definitions   ↑ ↓ History   B Back",
                "← → 切页    A 计算口径    ↑ ↓ 翻历史    B 返回",
            ),
            15,
            GOLD,
        );
    }
    pub(super) fn spread(&mut self, tour: &Tour, view: &View, visible: usize, settled: bool) {
        let tr = |en, zh| view.text(en, zh);
        let hand = tour.hand.as_ref().unwrap();
        let venue = Venue::at_deal(tour);
        self.venue_header(
            venue,
            view,
            &format!("{}  /  {:02}", tr("SHOWDOWN", "同桌摊牌"), tour.number),
        );
        self.venue_table(venue, 68);
        let hero = hand.ids.iter().position(|&id| id == 0).unwrap();
        let stage = if settled {
            tr("Final board", "最终公共牌")
        } else {
            [
                "",
                "",
                "",
                tr("Flop", "翻牌"),
                tr("Turn", "转牌"),
                tr("River", "河牌"),
            ][visible]
        };
        self.center(320, 52, stage, 15, MUTE);
        let layout = [
            (320, 310),
            (166, 298),
            (74, 223),
            (82, 140),
            (226, 105),
            (409, 105),
            (556, 140),
            (566, 223),
            (476, 298),
        ];
        for seat in 0..hand.ids.len() {
            let step = (seat + hand.ids.len() - hero) % hand.ids.len();
            let slot = (step * 9 + hand.ids.len() / 2) / hand.ids.len();
            let (x, y) = if hand.ids.len() == 2 && step == 1 {
                (320, 106)
            } else {
                layout[slot % 9]
            };
            let id = hand.ids[seat];
            let live = hand.live[seat];
            let out = settled && tour.chips[id] == 0;
            let lit = live && !out;
            let winner = settled && hand.main_winners.contains(&seat);
            let edge = if winner {
                GOLD
            } else if lit {
                BLUE_INK
            } else {
                EDGE
            };
            self.rect((x - 59) as f32, (y - 29) as f32, 118., 69., edge);
            self.rect(
                (x - 58) as f32,
                (y - 28) as f32,
                116.,
                67.,
                if lit { venue.seat_fill() } else { 0x172028 },
            );
            let name = if id == 0 { tr("You", "你") } else { NAMES[id] };
            self.center(
                x,
                y - 28,
                &format!(
                    "{} · {name}",
                    position(hand.ids.len(), hand.button, seat, view.zh)
                ),
                13,
                if lit { NIGHT } else { MUTE },
            );
            let big_seat = if hand.ids.len() == 2 {
                (hand.button + 1) % 2
            } else {
                (hand.button + 2) % hand.ids.len()
            };
            let behind = if settled {
                tour.chips[id]
            } else {
                tour.before[id] - hand.paid[seat] - if seat == big_seat { hand.ante } else { 0 }
            };
            if live {
                for (index, &card) in hand.hole[seat].iter().enumerate() {
                    self.card(x - 55 + index as i32 * 33, y - 8, Some(card), 30, 33);
                }
                self.center(
                    x + 32,
                    y - 3,
                    &depth(behind, hand.bb),
                    if behind / hand.bb >= 100 { 11 } else { 12 },
                    if lit { NIGHT } else { MUTE },
                );
                let value = if out {
                    tr("OUT", "已淘汰").into()
                } else if settled && hand.won[seat] > 0 {
                    format!("+{}", money(hand.won[seat]))
                } else if settled {
                    let (_, score) = best_five(hand, seat);
                    [
                        tr("High card", "高牌"),
                        tr("Pair", "一对"),
                        tr("Two pair", "两对"),
                        tr("Trips", "三条"),
                        tr("Straight", "顺子"),
                        tr("Flush", "同花"),
                        tr("Full house", "葫芦"),
                        tr("Quads", "四条"),
                        tr("Straight flush", "同花顺"),
                    ][(score >> 20) as usize]
                        .into()
                } else {
                    String::new()
                };
                self.center(x, y + 24, &value, 12, if lit { NIGHT } else { MUTE });
            } else {
                self.center(x, y + 21, &depth(behind, hand.bb), 12, MUTE);
                self.center(
                    x,
                    y - 1,
                    if out {
                        tr("OUT", "已淘汰")
                    } else {
                        tr("Folded", "已弃牌")
                    },
                    14,
                    MUTE,
                );
            }
        }
        self.center(
            320,
            161,
            &format!(
                "{}  {}",
                tr("Pot", "底池"),
                money(hand.ante + hand.paid.iter().sum::<i32>())
            ),
            16,
            GOLD,
        );
        for index in 0..5 {
            self.card(
                214 + index as i32 * 44,
                187,
                (index < visible).then_some(hand.board[index]),
                39,
                53,
            );
        }
        if settled {
            let winners = hand
                .main_winners
                .iter()
                .map(|&seat| {
                    if hand.ids[seat] == 0 {
                        tr("You", "你")
                    } else {
                        NAMES[hand.ids[seat]]
                    }
                })
                .collect::<Vec<_>>()
                .join(" / ");
            self.center(
                320,
                359,
                &format!("{}  {winners}", tr("Main pot", "主池赢家")),
                if winners.len() > 40 { 16 } else { 21 },
                GOLD,
            );
            let best = best_five(hand, hand.main_winners[0]).1;
            let rival = (0..hand.ids.len())
                .filter(|seat| hand.live[*seat] && !hand.main_winners.contains(seat))
                .map(|seat| best_five(hand, seat).1)
                .max();
            let reason = if hand.main_winners.len() > 1 {
                tr("Tied best five", "最佳五张相同，平分主池").into()
            } else {
                rival
                    .map(|other| crate::classic::broadcast::settle_reason(best, other, view.zh))
                    .unwrap_or_default()
            };
            if let Some(&winner) = hand.main_winners.first() {
                let (five, score) = best_five(hand, winner);
                let kind = [
                    tr("High card", "高牌"),
                    tr("Pair", "一对"),
                    tr("Two pair", "两对"),
                    tr("Trips", "三条"),
                    tr("Straight", "顺子"),
                    tr("Flush", "同花"),
                    tr("Full house", "葫芦"),
                    tr("Quads", "四条"),
                    tr("Straight flush", "同花顺"),
                ][(score >> 20) as usize];
                self.center(
                    320,
                    247,
                    &format!("{}   {kind}", five.map(card_text).join("  ")),
                    14,
                    GOLD,
                );
            }
            self.center(320, 390, &reason, 17, IVORY);
            self.center(
                320,
                417,
                &format!(
                    "{} {:+}    ·    {} {}",
                    tr("Your net", "你本手净变化"),
                    tour.chips[0] - tour.before[0],
                    tr("Stack", "剩余筹码"),
                    money(tour.chips[0])
                ),
                15,
                MUTE,
            );
        } else {
            self.center(
                320,
                383,
                tr("All live hands are face up", "所有仍在争池的底牌已亮出"),
                18,
                IVORY,
            );
        }
        self.label(
            20,
            451,
            tr(
                "A Continue     Y / U Statistics",
                "A 继续      Y / U 数据复盘",
            ),
            15,
            GOLD,
        );
    }
}
const BLUE_INK: u32 = 0x83d9c5;
