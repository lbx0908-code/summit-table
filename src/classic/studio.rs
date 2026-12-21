use super::*;
use crate::classic::broadcast::{best_five, COUNTRIES};
use tiny_skia::{FilterQuality, PixmapPaint};
const CORAL: u32 = 0xeb8a74;
const BLUE: u32 = 0x7ad6cd;
impl Canvas {
    pub(super) fn dim_portrait(&mut self, x: i32, y: i32, size: i32) {
        let stride = self.pixels.width() as usize;
        let pixels = self.pixels.data_mut();
        for row in y..y + size {
            for col in x..x + size {
                let offset = (row as usize * stride + col as usize) * 4;
                let gray = ((pixels[offset] as u16
                    + 2 * pixels[offset + 1] as u16
                    + pixels[offset + 2] as u16)
                    / 11) as u8;
                pixels[offset..offset + 3].fill(gray);
            }
        }
    }
    pub(super) fn portrait(&mut self, id: usize, x: i32, y: i32, size: i32) {
        let portrait = &self.portraits[id];
        let scale = size as f32 / portrait.width() as f32;
        let style = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        self.pixels.draw_pixmap(
            0,
            0,
            portrait.as_ref(),
            &style,
            Transform::from_row(scale, 0., 0., scale, x as f32, y as f32),
            None,
        );
    }
    fn polygon(&mut self, points: &[(f32, f32)], color: u32) {
        let mut path = PathBuilder::new();
        path.move_to(points[0].0, points[0].1);
        for &(x, y) in &points[1..] {
            path.line_to(x, y);
        }
        path.close();
        self.pixels.fill_path(
            &path.finish().unwrap(),
            &paint(color),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    pub(super) fn flag(&mut self, id: usize, x: i32, y: i32, size: i32) {
        let code = COUNTRIES[id];
        let white = 0xf4f1e7;
        let red = 0xc74244;
        let blue = 0x234c83;
        let green = 0x277b50;
        let yellow = 0xf2bc45;
        let (vertical, colors) = match code {
            "FRA" => (true, [blue, white, red]),
            "ITA" => (true, [green, white, red]),
            "NGR" => (true, [green, white, green]),
            "BEL" => (true, [NIGHT, yellow, red]),
            "IRL" => (true, [green, white, 0xeb923f]),
            "MEX" => (true, [green, white, red]),
            "GER" => (false, [NIGHT, red, yellow]),
            "NED" => (false, [red, white, blue]),
            "AUT" => (false, [red, white, red]),
            "GHA" => (false, [red, yellow, green]),
            "IND" => (false, [0xe89b48, white, green]),
            "ARG" => (false, [0x70b6de, white, 0x70b6de]),
            "ESP" => (false, [red, yellow, red]),
            "CHN" | "DEN" => (false, [red; 3]),
            "BRA" => (false, [green; 3]),
            "SWE" => (false, [blue; 3]),
            _ => (false, [white; 3]),
        };
        let (x, y, width, height) = (x as f32, y as f32, size as f32, (size * 2 / 3) as f32);
        for (index, &color) in colors.iter().enumerate() {
            let n = index as f32;
            if vertical {
                self.rect(x + n * width / 3., y, width / 3. + 0.4, height, color);
            } else {
                self.rect(x, y + n * height / 3., width, height / 3. + 0.4, color);
            }
        }
        let dot = |canvas: &mut Self, dx: f32, dy: f32, r: f32, color| {
            canvas.oval(x + dx * width, y + dy * height, width * r, width * r, color)
        };
        match code {
            "CHN" => {
                self.star(x + width * 0.26, y + height * 0.31, width * 0.13, yellow);
                for (dx, dy) in [(0.46, 0.13), (0.55, 0.26), (0.55, 0.43), (0.46, 0.53)] {
                    dot(self, dx, dy, 0.031, yellow);
                }
            }
            "JPN" => dot(self, 0.5, 0.5, 0.19, red),
            "KOR" => {
                dot(self, 0.5, 0.5, 0.17, blue);
                self.oval(
                    x + width * 0.5,
                    y + height * 0.42,
                    width * 0.15,
                    width * 0.082,
                    red,
                );
                for (dx, dy) in [(0.15, 0.2), (0.73, 0.2), (0.15, 0.75), (0.73, 0.75)] {
                    self.rect(
                        x + dx * width,
                        y + dy * height,
                        width * 0.13,
                        height * 0.12,
                        NIGHT,
                    );
                }
            }
            "FIN" | "SWE" | "DEN" => {
                let color = if code == "FIN" {
                    blue
                } else if code == "SWE" {
                    yellow
                } else {
                    white
                };
                self.rect(x + width * 0.31, y, width * 0.14, height, color);
                self.rect(x, y + height * 0.41, width, height * 0.21, color);
            }
            "BRA" => {
                self.polygon(
                    &[
                        (x + width * 0.06, y + height * 0.5),
                        (x + width * 0.5, y + height * 0.12),
                        (x + width * 0.94, y + height * 0.5),
                        (x + width * 0.5, y + height * 0.88),
                    ],
                    yellow,
                );
                dot(self, 0.5, 0.5, 0.16, blue);
            }
            "IND" => dot(self, 0.5, 0.5, 0.085, blue),
            "ARG" => dot(self, 0.5, 0.5, 0.075, yellow),
            "MEX" => dot(self, 0.5, 0.52, 0.075, BRASS),
            "GHA" => self.star(x + width / 2., y + height / 2., height * 0.20, NIGHT),
            _ => {}
        }
    }
    fn star(&mut self, x: f32, y: f32, radius: f32, color: u32) {
        let points: Vec<_> = (0..10)
            .map(|index| {
                let angle = index as f32 * std::f32::consts::PI / 5. - std::f32::consts::FRAC_PI_2;
                let r = if index % 2 == 0 {
                    radius
                } else {
                    radius * 0.41
                };
                (x + r * angle.cos(), y + r * angle.sin())
            })
            .collect();
        self.polygon(&points, color);
    }
    pub(super) fn chip_flight(
        &mut self,
        start: (i32, i32),
        end: (i32, i32),
        progress: f32,
        amount: i32,
    ) {
        let count = if amount >= 10000 { 8 } else { 5 };
        for index in 0..count {
            let t = (progress * 1.6 - index as f32 * 0.07).clamp(0., 1.);
            let ease = t * t * (3. - 2. * t);
            let x = start.0 as f32 + (end.0 - start.0) as f32 * ease + (index % 3) as f32 * 4. - 4.;
            let y = start.1 as f32 + (end.1 - start.1) as f32 * ease
                - 38. * (std::f32::consts::PI * t).sin()
                - (index / 3) as f32 * 3.;
            let face = if index % 2 == 0 { 0xb84e44 } else { 0x376c9a };
            self.oval(x, y + 2., 7., 3.8, NIGHT);
            self.oval(x, y, 7., 3.7, IVORY);
            self.oval(x, y, 4.7, 2.6, face);
        }
    }
    fn flip(&mut self, x: i32, y: i32, card: u8, width: i32, height: i32, progress: f32) {
        let t = progress.clamp(0., 1.);
        let span = ((t * std::f32::consts::PI).cos().abs() * width as f32).max(1.) as i32;
        if t >= 0.98 {
            self.card(x, y, Some(card), width, height);
            return;
        }
        let left = x + (width - span) / 2;
        self.rect(
            left as f32,
            y as f32,
            span as f32,
            height as f32,
            if t < 0.5 { BRASS } else { IVORY },
        );
        if t < 0.5 && span > 5 {
            self.rect(
                (left + 2) as f32,
                (y + 2) as f32,
                (span - 4) as f32,
                (height - 4) as f32,
                PANEL,
            );
            self.line(
                &[
                    ((left + 2) as f32, (y + 3) as f32),
                    ((left + span - 2) as f32, (y + height - 3) as f32),
                ],
                1.,
                BRASS,
            );
        }
        if t > 0.5 && span > width * 3 / 4 {
            self.card(left, y, Some(card), span, height);
        }
    }
    pub(super) fn studio(&mut self, tour: &Tour, view: &View, shot: &Shot) {
        let tr = |en, zh| view.text(en, zh);
        let hand = tour.hand.as_ref().unwrap();
        let age = view.show.elapsed;
        let title = match shot {
            Shot::AllIn(_) => tr("ALL IN", "全下通报"),
            Shot::Explain => tr("SHOWDOWN", "进入摊牌"),
            Shot::Recap => tr("HAND SUMMARY", "本手结算"),
            Shot::Opening => tr("SEATS OPEN", "选手入场"),
            Shot::Reveal(_) | Shot::Runout(_) => tr("SHOWDOWN", "摊牌时刻"),
            Shot::Compare(_) => tr("BEST FIVE", "胜负判定"),
            Shot::Award(_) => tr("POT AWARD", "收池时刻"),
            Shot::Exit(_) => tr("FIELD UPDATE", "淘汰播报"),
            Shot::Advance(_) => tr("TOURNAMENT", "晋级时刻"),
        };
        let venue = match shot {
            Shot::Advance(remaining) => Venue::field(*remaining),
            _ => Venue::at_deal(tour),
        };
        self.venue_header(venue, view, &format!("{}   /   {:02}", title, tour.number));
        if venue == Venue::Opening {
            self.oval(320., 268., 420., 183., 0x12373b);
            self.oval(320., 270., 410., 177., 0x163e40);
        } else {
            self.venue_table(venue, 88);
        }
        let pot = hand.paid.iter().sum::<i32>() + hand.ante;
        let display_name = |id: usize| if id == 0 { tr("YOU", "你") } else { NAMES[id] };
        let category = |score: u32| {
            [
                tr("High card", "高牌"),
                tr("One pair", "一对"),
                tr("Two pair", "两对"),
                tr("Three of a kind", "三条"),
                tr("Straight", "顺子"),
                tr("Flush", "同花"),
                tr("Full house", "葫芦"),
                tr("Four of a kind", "四条"),
                tr("Straight flush", "同花顺"),
            ][(score >> 20) as usize]
        };
        match shot {
            Shot::AllIn(event) => {
                use crate::classic::poker::AllInKind::*;
                let id = hand.ids[event.seat];
                self.rect(18., 66., 604., 353., 0x643a32);
                self.rect(21., 69., 598., 347., 0x281d22);
                let light = (1. - age.min(1.)).powi(2);
                self.rect(21., 69., 598., 5. + 8. * light, 0xe6a963);
                self.portrait(id, 42, 115, 126);
                self.flag(id, 46, 216, 29);
                self.label(190, 89, "ALL IN", 48, GOLD);
                let verb = match event.kind {
                    Call => tr("calls all in", "跟注全下"),
                    Raise => tr("raises all in", "加注全下"),
                    SmallBlind => tr("all in on the small blind", "缴小盲后全下"),
                    BigBlind => tr("all in on forced bets", "缴大盲或前注后全下"),
                };
                self.label(
                    192,
                    164,
                    &format!("{}  ·  {verb}", display_name(id)),
                    19,
                    IVORY,
                );
                self.label(
                    191,
                    202,
                    &format!("{}  {}", tr("Pushed", "本次投入"), money(event.amount)),
                    25,
                    GOLD,
                );
                let reason = match event.kind {
                    Call => tr(
                        "Calling used the player's remaining stack.",
                        "这次跟注用完了该选手的剩余筹码。",
                    ),
                    Raise => tr(
                        "The player raised with their entire remaining stack.",
                        "该选手把剩余筹码全部用于这次加注。",
                    ),
                    SmallBlind | BigBlind => tr(
                        "Mandatory bets used the stack before any action.",
                        "开局按规则扣盲注或前注时，筹码已全部投入。",
                    ),
                };
                self.center(320, 265, reason, 17, IVORY);
                let detail = if matches!(event.kind, BigBlind) {
                    format!(
                        "{} {}   +   {} {}",
                        tr("Blind", "大盲"),
                        money(event.total),
                        tr("Ante", "前注"),
                        money(event.amount - event.total)
                    )
                } else {
                    format!(
                        "{} {}   ·   {} 0",
                        tr("Street total", "本轮已下"),
                        money(event.total),
                        tr("Behind", "座位剩余")
                    )
                };
                self.center(320, 302, &detail, 16, MUTE);
                self.chip_flight((93, 373), (502, 374), (age / 0.9).min(1.), event.amount);
                self.center(
                    320,
                    379,
                    tr(
                        "Player stays in the pot. Other seats may still act.",
                        "该选手保留争池资格，其他选手仍可行动。",
                    ),
                    15,
                    MUTE,
                );
            }
            Shot::Explain => {
                let live = hand.live.iter().filter(|&&value| value).count();
                let missing = 5 - [0, 3, 4, 5][hand.street];
                self.center(
                    320,
                    83,
                    tr("Betting is complete", "本手下注已结束"),
                    31,
                    GOLD,
                );
                self.center(
                    320,
                    151,
                    &if view.zh {
                        format!("剩余 {live} 位选手争夺 {} 筹码", money(pot))
                    } else {
                        format!("{live} players contest {} chips", money(pot))
                    },
                    21,
                    IVORY,
                );
                let detail = if missing > 0 {
                    if view.zh {
                        format!("接下来亮出底牌，补发剩余 {missing} 张公共牌。")
                    } else {
                        format!("Reveal the hands, then deal {missing} more board cards.")
                    }
                } else {
                    tr(
                        "The river is out. Turn over the live hands.",
                        "河牌已经发完，接下来亮出仍在争池的选手底牌。",
                    )
                    .into()
                };
                self.center(320, 211, &detail, 17, IVORY);
                self.center(
                    320,
                    269,
                    tr(
                        "Best five cards out of seven win each eligible pot.",
                        "每人用两张底牌和五张公共牌，选出最强的五张。",
                    ),
                    18,
                    BLUE,
                );
                let hero = hand.ids.iter().position(|&id| id == 0).unwrap();
                self.center(
                    320,
                    345,
                    if hand.live[hero] {
                        tr(
                            "You are still in this showdown.",
                            "你仍在争池，接下来可以看到自己的比牌结果。",
                        )
                    } else {
                        tr(
                            "You folded earlier. You are watching the other players.",
                            "你已弃牌，本次观看其他选手比牌。",
                        )
                    },
                    16,
                    MUTE,
                );
            }
            Shot::Recap => {
                let hero = hand.ids.iter().position(|&id| id == 0).unwrap();
                let net = tour.chips[0] - tour.before[0];
                self.label(32, 64, tr("Your hand", "你的本手结果"), 26, GOLD);
                self.right(
                    606,
                    66,
                    &format!("{net:+}"),
                    28,
                    if net >= 0 { BLUE } else { CORAL },
                );
                let hero_rank = if hand.live[hero] {
                    category(best_five(hand, hero).1)
                } else {
                    tr("Folded", "已弃牌")
                };
                self.card(35, 117, Some(hand.hole[hero][0]), 43, 57);
                self.card(85, 117, Some(hand.hole[hero][1]), 43, 57);
                self.label(151, 125, hero_rank, 22, IVORY);
                let names = hand
                    .main_winners
                    .iter()
                    .map(|&seat| display_name(hand.ids[seat]))
                    .collect::<Vec<_>>()
                    .join(" / ");
                self.label(35, 201, tr("Main pot", "主池归属"), 16, MUTE);
                self.label(
                    35,
                    232,
                    &names,
                    if names.chars().count() > 40 { 15 } else { 25 },
                    GOLD,
                );
                if hand.live[hero] && !hand.main_winners.contains(&hero) {
                    let winner = hand.main_winners[0];
                    let win = best_five(hand, winner).1;
                    let lost = best_five(hand, hero).1;
                    let why = if win >> 20 != lost >> 20 {
                        format!("{} > {}", category(win), category(lost))
                    } else {
                        crate::classic::broadcast::settle_reason(win, lost, view.zh)
                    };
                    self.label(
                        35,
                        275,
                        &format!("{}  {why}", tr("Deciding cards", "胜负关键")),
                        18,
                        IVORY,
                    );
                }
                self.rect(35., 320., 570., 1., BRASS);
                self.label(
                    35,
                    339,
                    &format!(
                        "{}  {}",
                        tr("Stack before hand", "开局筹码"),
                        money(tour.before[0])
                    ),
                    17,
                    MUTE,
                );
                self.right(
                    604,
                    339,
                    &format!(
                        "{}  {}",
                        tr("After settlement", "结算后筹码"),
                        money(tour.chips[0])
                    ),
                    17,
                    IVORY,
                );
                self.center(
                    320,
                    394,
                    if hand.debtor.is_some() {
                        tr(
                            "Net change includes the squid payout.",
                            "本手净变化已计入鱿鱼局结算。",
                        )
                    } else {
                        tr(
                            "The amount at top right is your net chip change.",
                            "右上角为你本手实际净赢或净输的筹码。",
                        )
                    },
                    16,
                    MUTE,
                );
            }
            Shot::Reveal(_) | Shot::Runout(_) => {
                let (visible, previous) = if let Shot::Runout(street) = shot {
                    ([0, 3, 4, 5][*street], [0, 3, 4, 5][street - 1])
                } else {
                    let visible = [0, 3, 4, 5][hand.street];
                    (visible, visible)
                };
                self.label(28, 55, tr("COMMUNITY CARDS", "公共牌"), 14, MUTE);
                self.right(
                    612,
                    53,
                    &format!("{}  {}", tr("POT", "底池"), money(pot)),
                    18,
                    GOLD,
                );
                for (index, &card) in hand.board.iter().enumerate() {
                    let x = 171 + index as i32 * 62;
                    if index >= visible {
                        self.card(x, 89, None, 51, 69);
                    } else if index >= previous {
                        self.flip(
                            x,
                            89,
                            card,
                            51,
                            69,
                            (age - index.saturating_sub(previous) as f32 * 0.11) / 0.4,
                        );
                    } else {
                        self.card(x, 89, Some(card), 51, 69);
                    }
                }
                let selected: Vec<usize> = match shot {
                    Shot::Reveal(pair) => pair.clone(),
                    _ => hand
                        .live
                        .iter()
                        .enumerate()
                        .filter_map(|(idx, &live)| live.then_some(idx))
                        .take(2)
                        .collect(),
                };
                for (index, &seat) in selected.iter().enumerate() {
                    let x = if selected.len() == 1 {
                        177
                    } else {
                        19 + index as i32 * 307
                    };
                    let id = hand.ids[seat];
                    self.rect(x as f32, 190., 295., 197., BRASS);
                    self.rect((x + 1) as f32, 191., 293., 195., DEEP);
                    self.portrait(id, x + 12, 204, 88);
                    self.flag(id, x + 15, 275, 24);
                    self.label(x + 13, 307, display_name(id), 22, IVORY);
                    self.label(x + 14, 345, COUNTRIES[id], 14, MUTE);
                    for (hole_index, &card) in hand.hole[seat].iter().enumerate() {
                        let p = if matches!(shot, Shot::Runout(_)) {
                            1.
                        } else {
                            (age - index as f32 * 0.34 - hole_index as f32 * 0.10) / 0.42
                        };
                        self.flip(x + 112 + hole_index as i32 * 79, 213, card, 66, 91, p);
                    }
                    let mut cards = hand.board[..visible].to_vec();
                    cards.extend(hand.hole[seat]);
                    if age > 0.85 || matches!(shot, Shot::Runout(_)) {
                        self.label(x + 112, 328, category(crate::classic::poker::rank(&cards)), 18, BLUE);
                    }
                }
                self.center(
                    320,
                    405,
                    if let Shot::Runout(street) = shot {
                        [
                            "",
                            tr("The flop", "翻牌"),
                            tr("The turn", "转牌"),
                            tr("The river", "河牌"),
                        ][*street]
                    } else {
                        tr("Players turn over their cards", "选手亮出底牌")
                    },
                    18,
                    IVORY,
                );
            }
            Shot::Compare(seat) | Shot::Award(seat) => {
                let award = matches!(shot, Shot::Award(_));
                let id = hand.ids[*seat];
                let shared = hand.main_winners.len() > 1;
                self.portrait(id, 38, 80, 134);
                self.flag(id, 44, 185, 34);
                self.label(
                    194,
                    81,
                    if award {
                        tr("POT AWARD", "底池分配")
                    } else if shared {
                        tr("SPLIT MAIN POT", "平分主池")
                    } else {
                        tr("MAIN POT WINNER", "主池赢家")
                    },
                    17,
                    GOLD,
                );
                self.label(190, 110, display_name(id), 40, IVORY);
                self.label(195, 177, COUNTRIES[id], 18, MUTE);
                if award {
                    self.center(320, 237, &format!("+{}", money(hand.won[*seat])), 46, GOLD);
                    self.chip_flight((496, 308), (112, 231), age / 0.95, hand.won[*seat]);
                    let lines: Vec<_> = hand
                        .pots
                        .iter()
                        .enumerate()
                        .filter_map(|(index, pool)| {
                            let (_, share) =
                                pool.shares.iter().find(|(winner, _)| winner == seat)?;
                            let name = if pool.refund {
                                tr("Uncalled return", "未跟注退回").into()
                            } else if index == 0 {
                                tr("Main pot", "主池").into()
                            } else {
                                format!("{} {index}", tr("Side pot", "边池"))
                            };
                            Some(format!("{name}  {}", money(*share)))
                        })
                        .collect();
                    for (index, line) in lines.iter().enumerate() {
                        self.label(
                            37 + (index % 3) as i32 * 197,
                            316 + (index / 3) as i32 * 24,
                            line,
                            15,
                            IVORY,
                        );
                    }
                    self.center(
                        320,
                        394,
                        if hand.showdown {
                            tr("Chips pushed to seat", "筹码推向选手席")
                        } else {
                            tr("Uncontested pot", "其余选手已弃牌")
                        },
                        18,
                        IVORY,
                    );
                } else {
                    let (cards, score) = best_five(hand, *seat);
                    let rival = (0..hand.ids.len())
                        .filter(|&other| other != *seat && hand.live[other] && hand.paid[other] > 0)
                        .map(|other| (other, best_five(hand, other).1))
                        .max_by_key(|(_, strength)| *strength);
                    if let Some((other, strength)) = rival {
                        let opponent = hand.ids[other];
                        self.portrait(opponent, 479, 81, 75);
                        self.flag(opponent, 483, 137, 22);
                        self.label(477, 161, display_name(opponent), 17, IVORY);
                        self.label(477, 186, category(strength), 15, MUTE);
                        self.center(
                            320,
                            420,
                            &crate::classic::broadcast::settle_reason(score, strength, view.zh),
                            16,
                            BLUE,
                        );
                        self.center(
                            425,
                            111,
                            if strength == score { "=" } else { "VS" },
                            21,
                            BRASS,
                        );
                    }
                    self.label(37, 235, category(score), 28, GOLD);
                    self.right(605, 247, tr("BEST FIVE CARDS", "最佳五张"), 15, MUTE);
                    for (index, &card) in cards.iter().enumerate() {
                        let x = 40 + index as i32 * 113;
                        self.card(x, 293, Some(card), 82, 100);
                        self.label(
                            x + 1,
                            395,
                            if hand.hole[*seat].contains(&card) {
                                tr("Hole card", "底牌")
                            } else {
                                tr("Board", "公共牌")
                            },
                            13,
                            if hand.hole[*seat].contains(&card) {
                                GOLD
                            } else {
                                MUTE
                            },
                        );
                    }
                }
            }
            Shot::Exit(rows) => {
                self.label(28, 67, tr("Eliminated", "选手出局"), 33, CORAL);
                for (index, &(id, place)) in rows.iter().enumerate() {
                    let y = 132 + index as i32 * 92;
                    self.rect(28., y as f32, 584., 79., DEEP);
                    self.portrait(id, 36, y + 5, 68);
                    self.flag(id, 116, y + 15, 24);
                    self.label(148, y + 9, COUNTRIES[id], 16, MUTE);
                    self.label(116, y + 34, display_name(id), 23, IVORY);
                    self.right(587, y + 13, &format!("#{place}"), 34, GOLD);
                }
                self.right(
                    608,
                    409,
                    &format!(
                        "{}  {}",
                        tr("Players remaining", "场上剩余"),
                        tour.chips.iter().filter(|&&v| v > 0).count()
                    ),
                    17,
                    IVORY,
                );
            }
            Shot::Opening | Shot::Advance(_) => {
                let stage = if let Shot::Advance(stage) = shot {
                    *stage
                } else {
                    27
                };
                self.chip(320., 157., 72.);
                self.center(
                    320,
                    252,
                    match stage {
                        27 => tr("Shuffle up and deal", "选手就位，比赛开始"),
                        18 => tr("Final two tables", "晋级最后两桌"),
                        9 => tr("The final table", "晋级决赛桌"),
                        2 => tr("Heads-up", "进入冠军单挑"),
                        _ => tr("Tournament champion", "锦标赛冠军"),
                    },
                    36,
                    GOLD,
                );
                let line = if stage == 27 {
                    tr(
                        "27 seats   /   60,000 starting chips",
                        "27 席开赛   /   起始筹码 60,000",
                    )
                    .into()
                } else {
                    format!(
                        "{}  {} / 27",
                        tr("Players remaining", "场上剩余"),
                        tour.chips.iter().filter(|&&v| v > 0).count()
                    )
                };
                self.center(320, 320, &line, 19, IVORY);
            }
        }
        self.rect(
            0.,
            446.,
            640. * (age / shot.length()).clamp(0., 1.),
            2.,
            GOLD,
        );
        self.label(
            24,
            453,
            if shot.holds() {
                tr("A  Continue when ready", "按 A 继续，画面会在此停留")
            } else {
                tr("A  Next shot", "A  下一镜头")
            },
            14,
            if shot.holds() { GOLD } else { MUTE },
        );
        self.right(614, 453, tr("X  Sound", "X  音效"), 14, MUTE);
    }
}
