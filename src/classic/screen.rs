use crate::classic::broadcast::{seat_position, Broadcast, Shot};
use crate::classic::{
    poker::{Move, Tour, NAMES},
    profile::Profile,
};
use fontdue::{Font, FontSettings};
#[path = "review.rs"]
mod review;
#[path = "studio.rs"]
mod studio;
#[path = "venue.rs"]
pub(crate) mod venue;
use std::collections::HashMap;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};
use venue::{depth, Venue};

const NIGHT: u32 = 0x081920;
const DEEP: u32 = 0x0d252d;
const PANEL: u32 = 0x17323b;
const EDGE: u32 = 0x35505a;
const IVORY: u32 = 0xf7f1df;
const MUTE: u32 = 0xa3b8b7;
const GOLD: u32 = 0xf0c479;
const BRASS: u32 = 0x8d704b;
const FELT: u32 = 0x12504c;
#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Stats,
    Lobby,
    Table,
    Rules,
    Pause,
    Raise,
    Confirm,
    Result,
}
pub struct View {
    pub stats_tab: usize,
    pub stats_offset: usize,
    pub stats_from: Page,
    pub stats_detail: bool,
    pub hand_groups: bool,
    pub show: Broadcast,
    pub page: Page,
    pub choice: usize,
    pub squid: bool,
    pub zh: bool,
    pub amount: i32,
    pub pending: Option<Move>,
    pub notice: String,
}
impl View {
    pub fn text<'a>(&self, english: &'a str, chinese: &'a str) -> &'a str {
        if self.zh {
            chinese
        } else {
            english
        }
    }
}
pub struct Canvas {
    pub pixels: Pixmap,
    portraits: Vec<Pixmap>,
    rails: [Pixmap; 4],
    font: Font,
    cache: HashMap<(char, u16), (fontdue::Metrics, Vec<u8>)>,
}
fn paint(hex: u32) -> Paint<'static> {
    let mut brush = Paint::default();
    brush.anti_alias = true;
    brush.set_color_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255);
    brush
}
impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        let font = Font::from_bytes(
            include_bytes!("../../assets/scoreboard.ttf") as &[u8],
            FontSettings::default(),
        )
        .unwrap();
        let atlas =
            Pixmap::decode_png(include_bytes!("../../assets/portraits.png")).expect("portrait atlas");
        let portraits = (0..27u32)
            .map(|id| {
                let side = atlas.width() / 6 - 3;
                atlas
                    .clone_rect(
                        tiny_skia::IntRect::from_xywh(
                            (atlas.width() * (id % 6) / 6 + 1) as i32,
                            (atlas.height() * (id / 6) / 6 + 1) as i32,
                            side,
                            side,
                        )
                        .unwrap(),
                    )
                    .unwrap()
            })
            .collect();
        Self {
            rails: [
                &include_bytes!("../../assets/championship-table.png")[..],
                &include_bytes!("../../assets/sapphire-table.png")[..],
                &include_bytes!("../../assets/ruby-table.png")[..],
                &include_bytes!("../../assets/crown-table.png")[..],
            ]
            .map(|image| Pixmap::decode_png(image).expect("tournament table")),
            portraits,
            pixels: Pixmap::new(width, height).unwrap(),
            font,
            cache: HashMap::new(),
        }
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, hex: u32) {
        if let Some(rect) = Rect::from_xywh(x, y, w, h) {
            self.pixels
                .fill_rect(rect, &paint(hex), Transform::identity(), None);
        }
    }
    fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, hex: u32) {
        let rect = Rect::from_xywh(cx - rx, cy - ry, 2. * rx, 2. * ry).unwrap();
        let path = PathBuilder::from_oval(rect).unwrap();
        self.pixels.fill_path(
            &path,
            &paint(hex),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    fn line(&mut self, points: &[(f32, f32)], width: f32, hex: u32) {
        let mut path = PathBuilder::new();
        path.move_to(points[0].0, points[0].1);
        for &(x, y) in &points[1..] {
            path.line_to(x, y);
        }
        self.pixels.stroke_path(
            &path.finish().unwrap(),
            &paint(hex),
            &Stroke {
                width,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }
    fn chip(&mut self, cx: f32, cy: f32, radius: f32) {
        self.oval(cx, cy + radius * 0.06, radius, radius, NIGHT);
        self.oval(cx, cy, radius, radius, BRASS);
        self.oval(cx, cy, radius * 0.95, radius * 0.95, DEEP);
        for index in 0..16 {
            let angle = index as f32 * std::f32::consts::TAU / 16.;
            self.line(
                &[
                    (
                        cx + radius * 0.79 * angle.cos(),
                        cy + radius * 0.79 * angle.sin(),
                    ),
                    (
                        cx + radius * 0.95 * angle.cos(),
                        cy + radius * 0.95 * angle.sin(),
                    ),
                ],
                radius * 0.08,
                GOLD,
            );
        }
        self.oval(cx, cy, radius * 0.74, radius * 0.74, BRASS);
        self.oval(cx, cy, radius * 0.71, radius * 0.71, FELT);
        self.line(
            &[
                (cx - radius * 0.53, cy + radius * 0.27),
                (cx - radius * 0.15, cy - radius * 0.30),
                (cx, cy - radius * 0.10),
                (cx + radius * 0.13, cy - radius * 0.36),
                (cx + radius * 0.51, cy + radius * 0.27),
                (cx - radius * 0.53, cy + radius * 0.27),
            ],
            radius * 0.045,
            GOLD,
        );
        self.line(
            &[
                (cx - radius * 0.23, cy + radius * 0.12),
                (cx - radius * 0.04, cy - radius * 0.14),
            ],
            radius * 0.03,
            GOLD,
        );
    }
    fn width(&self, text: &str, size: u16) -> i32 {
        text.chars()
            .map(|ch| self.font.metrics(ch, size as f32).advance_width.round() as i32)
            .sum()
    }
    fn label(&mut self, x: i32, y: i32, text: &str, size: u16, hex: u32) {
        let mut cursor = x;
        let stride = self.pixels.width() as i32;
        let height = self.pixels.height() as i32;
        for ch in text.chars() {
            let (metrics, bitmap) = self
                .cache
                .entry((ch, size))
                .or_insert_with(|| self.font.rasterize(ch, size as f32));
            let left = cursor + metrics.xmin;
            let top = y + size as i32 - metrics.height as i32 - metrics.ymin;
            let data = self.pixels.data_mut();
            for row in 0..metrics.height {
                let py = top + row as i32;
                if !(0..height).contains(&py) {
                    continue;
                }
                for col in 0..metrics.width {
                    let px = left + col as i32;
                    if !(0..stride).contains(&px) {
                        continue;
                    }
                    let alpha = bitmap[row * metrics.width + col] as u32;
                    if alpha == 0 {
                        continue;
                    }
                    let index = ((py * stride + px) * 4) as usize;
                    for (channel, shift) in [16, 8, 0].iter().enumerate() {
                        data[index + channel] = (((hex >> shift & 255) * alpha
                            + data[index + channel] as u32 * (255 - alpha)
                            + 127)
                            / 255) as u8;
                    }
                }
            }
            cursor += metrics.advance_width.round() as i32;
        }
    }
    fn center(&mut self, x: i32, y: i32, text: &str, size: u16, hex: u32) {
        self.label(x - self.width(text, size) / 2, y, text, size, hex);
    }
    fn right(&mut self, x: i32, y: i32, text: &str, size: u16, hex: u32) {
        self.label(x - self.width(text, size), y, text, size, hex);
    }
    fn button(&mut self, x: i32, y: i32, w: i32, text: &str, active: bool) {
        self.rect(
            x as f32,
            y as f32,
            w as f32,
            37.,
            if active { GOLD } else { PANEL },
        );
        self.center(
            x + w / 2,
            y + 6,
            text,
            17,
            if active { NIGHT } else { IVORY },
        );
    }
    fn card(&mut self, x: i32, y: i32, card: Option<u8>, w: i32, h: i32) {
        let Some(card) = card else {
            self.rect(x as f32, y as f32, w as f32, h as f32, 0x32706a);
            self.rect(
                x as f32 + 1.,
                y as f32 + 1.,
                (w - 2) as f32,
                (h - 2) as f32,
                0x16443f,
            );
            self.center(x + w / 2, y + h / 2 - 6, "·", 14, 0x54817b);
            return;
        };
        self.rect(x as f32 + 2., y as f32 + 3., w as f32, h as f32, 0x0b302f);
        self.rect(x as f32, y as f32, w as f32, h as f32, IVORY);
        let suit = (card / 13) as usize;
        let color = if suit == 1 || suit == 2 {
            0xa63435
        } else {
            NIGHT
        };
        let ranks = [
            "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A",
        ];
        self.label(
            x + 4,
            y,
            ranks[(card % 13) as usize],
            (h as f32 * 0.39) as u16,
            color,
        );
        self.right(
            x + w - 4,
            y + h / 2 - 2,
            ["♠", "♥", "♦", "♣"][suit],
            (h as f32 * 0.37) as u16,
            color,
        );
    }
    fn header(&mut self, view: &View, right: &str) {
        self.rect(0., 0., 640., 42., DEEP);
        self.rect(0., 41., 640., 1., BRASS);
        self.chip(23., 20., 12.);
        self.label(44, 8, view.text("SUMMIT TABLE", "巅峰牌桌"), 18, IVORY);
        self.right(623, 11, right, 14, GOLD);
    }
    pub fn draw(&mut self, profile: &Profile, view: &View, instant: u64) {
        let tr = |en, zh| view.text(en, zh);
        self.pixels.fill(Color::from_rgba8(8, 25, 32, 255));
        match view.page {
            Page::Stats => self.review(profile, view),
            Page::Lobby => {
                self.header(view, tr("TOURNAMENT LOBBY", "赛事大厅"));
                for index in 0..6 {
                    self.line(
                        &[
                            (380. + index as f32 * 35., 47.),
                            (240. + index as f32 * 35., 250.),
                        ],
                        1.,
                        PANEL,
                    );
                }
                self.chip(501., 150., 78.);
                self.label(32, 68, "SUMMIT  /  CHAMPIONSHIP", 15, GOLD);
                self.label(28, 94, tr("Main Event", "巅峰主赛事"), 48, IVORY);
                self.label(
                    32,
                    172,
                    tr("27 seats  /  No-limit Hold’em", "27 席  /  无限注德州扑克"),
                    20,
                    MUTE,
                );
                self.rect(30., 220., 580., 1., BRASS);
                self.label(32, 232, tr("STARTING STACK", "起始筹码"), 14, MUTE);
                self.label(32, 250, "60,000", 26, IVORY);
                self.label(258, 232, tr("TIME BANK", "时间余额"), 14, MUTE);
                self.label(258, 250, &format!("{} min", profile.bank / 60), 26, GOLD);
                self.label(488, 232, tr("TITLES", "冠军次数"), 14, MUTE);
                self.label(488, 250, &format!("{:02}", profile.wins), 26, IVORY);
                let remaining = profile.until.saturating_sub(instant);
                let start = if remaining > 0 {
                    format!(
                        "{}  {:02}:{:02}",
                        tr("Cooldown", "冷却中"),
                        remaining / 60,
                        remaining % 60
                    )
                } else if profile.tour.is_some() {
                    tr("Resume tournament", "继续锦标赛").into()
                } else {
                    tr("Enter tournament", "进入锦标赛").into()
                };
                self.button(30, 309, 580, &start, view.choice == 0);
                self.button(
                    30,
                    354,
                    282,
                    if view.squid {
                        tr("Squid table  ·  ON", "鱿鱼局  ·  开")
                    } else {
                        tr("Squid table  ·  OFF", "鱿鱼局  ·  关")
                    },
                    view.choice == 1,
                );
                self.button(
                    328,
                    354,
                    282,
                    tr("Tournament rules", "赛事规则"),
                    view.choice == 2,
                );
                self.button(
                    30,
                    398,
                    580,
                    tr("Statistics and history", "数据复盘与历史战绩"),
                    view.choice == 3,
                );
                self.label(
                    30,
                    447,
                    tr(
                        "Y / U  Statistics     A  Enter     B  Exit",
                        "Y / U  数据复盘     A  确认     B  退出",
                    ),
                    15,
                    MUTE,
                );
            }
            Page::Table | Page::Raise | Page::Confirm => {
                let tour = profile
                    .tour
                    .as_ref()
                    .or(profile.final_replay.as_ref())
                    .unwrap();
                if matches!(view.show.shots.front(), Some(Shot::Recap | Shot::Runout(_))) {
                    let visible = match view.show.shots.front() {
                        Some(Shot::Runout(street)) => [0, 3, 4, 5][*street],
                        _ => 5,
                    };
                    self.spread(
                        tour,
                        view,
                        visible,
                        matches!(view.show.shots.front(), Some(Shot::Recap)),
                    );
                } else if let Some(shot) = view.show.shots.front() {
                    self.studio(tour, view, shot);
                } else {
                    self.table(tour, view);
                }
                if view.page == Page::Confirm {
                    let hand = tour.hand.as_ref().unwrap();
                    self.rect(39., 86., 562., 302., 0xd99863);
                    self.rect(42., 89., 556., 296., 0x251d22);
                    self.rect(42., 89., 556., 8., 0xd56346);
                    self.center(
                        320,
                        109,
                        tr("ALL IN   /   CONFIRM", "ALL IN   /   全下确认"),
                        27,
                        GOLD,
                    );
                    self.center(
                        320,
                        161,
                        &format!(
                            "{}  {}",
                            tr("Your remaining stack", "你仅剩的筹码"),
                            money(tour.chips[0])
                        ),
                        24,
                        IVORY,
                    );
                    let line = match view.pending {
                        Some(Move::Raise(total)) => format!(
                            "{} {}  ·  {} {}",
                            tr("Add", "再投入"),
                            money(tour.chips[0]),
                            tr("Raise to", "加注至"),
                            money(total)
                        ),
                        _ => format!(
                            "{} {}  ·  {} {}",
                            tr("Facing", "需跟注"),
                            money(hand.due()),
                            tr("You pay", "实际投入"),
                            money(tour.chips[0])
                        ),
                    };
                    self.center(320, 213, &line, 18, IVORY);
                    self.center(
                        320,
                        250,
                        tr(
                            "You will have 0 behind. You stay in this hand.",
                            "确认后剩余 0 筹码，你将留在本手争池。",
                        ),
                        16,
                        MUTE,
                    );
                    self.button(65, 307, 246, tr("Back", "返回"), view.choice == 0);
                    self.button(
                        329,
                        307,
                        246,
                        tr("Confirm ALL IN", "确认全下"),
                        view.choice == 1,
                    );
                    self.center(
                        320,
                        352,
                        tr(
                            "← / →  Select    A  Confirm    B  Back",
                            "← / →  选择    A  确认    B  返回",
                        ),
                        14,
                        MUTE,
                    );
                } else if view.page == Page::Raise {
                    self.rect(84., 133., 472., 197., BRASS);
                    self.rect(86., 135., 468., 193., DEEP);
                    self.center(
                        320,
                        145,
                        if view.amount == tour.hand.as_ref().unwrap().max_bet(&tour.chips) {
                            tr("ALL IN   /   RAISE TO", "全下   /   加注至")
                        } else {
                            tr("RAISE TO", "加注至")
                        },
                        18,
                        GOLD,
                    );
                    self.center(320, 171, &money(view.amount), 43, GOLD);
                    self.center(
                        320,
                        238,
                        tr(
                            "← / →   100 chips      ↑ / ↓   one big blind",
                            "← / →  调整 100 筹码      ↑ / ↓  一个大盲",
                        ),
                        16,
                        IVORY,
                    );
                    self.center(
                        320,
                        278,
                        tr(
                            "A  Confirm wager       B  Back",
                            "A  确认下注       B  返回",
                        ),
                        17,
                        IVORY,
                    );
                }
            }
            Page::Rules => {
                self.header(view, tr("TOURNAMENT RULES", "赛事规则"));
                let groups = [
                    (
                        tr("Freezeout", "冻结赛制"),
                        tr(
                            "27 seats × 60,000. No re-entry. One champion.",
                            "27 人各 60,000 筹码，一次参赛机会，最后一人夺冠。",
                        ),
                    ),
                    (
                        tr("Blinds and tables", "盲注与并桌"),
                        tr(
                            "Blinds rise every four hands. Chip denomination: 100.",
                            "每四手升盲，最小筹码为 100，余九人进决赛桌。",
                        ),
                    ),
                    (
                        tr("Squid tokens", "鱿鱼标记"),
                        tr(
                            "Win the main pot outright for a token. Ties skip.",
                            "独赢主池得一枚标记，平分无标记，每人限一枚。",
                        ),
                    ),
                    (
                        tr("Last without a token", "最后一位无标记者"),
                        tr(
                            "Pay each holder one starting BB of this token round.",
                            "向持标记者各付本轮起始的一个大盲，最多付剩余筹码。",
                        ),
                    ),
                    (
                        tr("Round reset", "轮次重置"),
                        tr(
                            "Reset after a payout or when the table changes.",
                            "结算或同桌人员变化即开新轮。鱿鱼局可在赛前开关。",
                        ),
                    ),
                    (
                        tr("Time bank", "时间余额"),
                        tr(
                            "Top three: +30 / +20 / +10 min. Others: 10 min cooldown.",
                            "冠亚季军各奖 30 / 20 / 10 分钟，其余冷却 10 分钟，余额先抵。",
                        ),
                    ),
                ];
                for (index, (head, body)) in groups.iter().enumerate() {
                    let top = 55 + index as i32 * 61;
                    self.label(28, top, head, 18, GOLD);
                    self.label(28, top + 25, body, 15, IVORY);
                }
                self.label(28, 440, tr("A / B   Back", "A / B   返回"), 16, MUTE);
            }
            Page::Pause | Page::Result => {
                self.header(view, tr("MAIN EVENT", "巅峰主赛事"));
                self.chip(320., 124., 52.);
                if view.page == Page::Pause {
                    self.center(320, 200, tr("Tournament paused", "比赛已暂停"), 34, IVORY);
                    self.center(
                        320,
                        262,
                        tr("Your current hand is saved.", "本手牌和筹码均已保存。"),
                        17,
                        MUTE,
                    );
                    self.button(
                        110,
                        320,
                        420,
                        tr("Return to table", "回到牌桌"),
                        view.choice == 0,
                    );
                    self.button(
                        110,
                        367,
                        420,
                        tr("Save and return to lobby", "存档并回大厅"),
                        view.choice == 1,
                    );
                } else {
                    let place = profile.last_place.unwrap_or(1);
                    let result = if place == 1 {
                        tr("Champion", "赛事冠军").into()
                    } else {
                        format!("{}  #{}", tr("Finish", "最终名次"), place)
                    };
                    self.center(320, 201, &result, 40, GOLD);
                    let note = if profile.last_prize > 0 {
                        format!(
                            "{}   +{} min",
                            tr("Podium time credit", "本次名次奖励"),
                            profile.last_prize / 60
                        )
                    } else {
                        format!(
                            "{}  {} min",
                            tr("Remaining cooldown", "剩余冷却"),
                            profile.until.saturating_sub(instant).div_ceil(60)
                        )
                    };
                    self.center(320, 267, &note, 19, IVORY);
                    self.center(
                        320,
                        305,
                        &format!("{}  {} min", tr("Bank", "时间余额"), profile.bank / 60),
                        16,
                        MUTE,
                    );
                    self.button(110, 376, 420, tr("Return to lobby", "回到赛事大厅"), true);
                }
            }
        }
        if !view.notice.is_empty() {
            self.rect(0., 449., 640., 31., 0x703a37);
            self.center(320, 454, &view.notice, 14, IVORY);
        }
    }
    fn table(&mut self, tour: &Tour, view: &View) {
        let tr = |en, zh| view.text(en, zh);
        let hand = tour.hand.as_ref().unwrap();
        let hero = hand.ids.iter().position(|&id| id == 0).unwrap();
        let entrants = tour.before.iter().filter(|&&stack| stack > 0).count();
        let venue = Venue::field(entrants);
        let stage = match venue {
            Venue::Crown => tr("HEADS-UP", "冠军单挑"),
            Venue::Ruby => tr("FINAL TABLE", "决赛桌"),
            Venue::Sapphire => tr("LAST TWO TABLES", "最后两桌"),
            Venue::Opening => tr("MAIN EVENT", "主赛事"),
        };
        self.venue_header(
            venue,
            view,
            &format!("{}  /  {}  {:02}", stage, tr("HAND", "手牌"), tour.number),
        );
        self.label(
            17,
            47,
            &format!(
                "LV {:02}   {} / {}",
                tour.level() + 1,
                money(if hand.chip_unit == 1 {
                    hand.bb / 2
                } else {
                    crate::classic::poker::small_blind(hand.bb)
                }),
                money(hand.bb)
            ),
            15,
            IVORY,
        );
        self.right(
            623,
            47,
            &format!(
                "{} / 27   ·   {}",
                entrants,
                if tour.squid {
                    tr("SQUID", "鱿鱼局")
                } else {
                    tr("CLASSIC", "常规赛")
                }
            ),
            15,
            GOLD,
        );
        self.venue_table(venue, 73);
        for index in 0..hand.ids.len() {
            let id = hand.ids[index];
            let (x, y) = seat_position(hand, index);
            let active = !hand.done && hand.actor == index;
            let out = hand.done && tour.chips[id] == 0;
            let lit = hand.live[index] && !out;
            let marked = tour.tables[0].marks.contains(&id);
            let edge = if active {
                GOLD
            } else if lit {
                0xa2e6ca
            } else {
                0x38434a
            };
            self.rect((x - 62) as f32, (y - 20) as f32, 124., 45., edge);
            self.rect(
                (x - 61) as f32,
                (y - 19) as f32,
                122.,
                43.,
                if active {
                    0xf1cf83
                } else if lit {
                    venue.seat_fill()
                } else {
                    0x172028
                },
            );
            self.portrait(id, x - 60, y - 18, 40);
            self.flag(id, x - 59, y + 11, 16);
            if !lit {
                self.dim_portrait(x - 60, y - 18, 40);
            }
            let role = crate::classic::stats::position(hand.ids.len(), hand.button, index, view.zh);
            let role_width = self.width(role, 13) + 10;
            let role_x = if id == 0 { x + 62 - role_width } else { x - 62 };
            self.rect(
                role_x as f32,
                (y - 36) as f32,
                role_width as f32,
                16.,
                if index == hand.button { BRASS } else { PANEL },
            );
            self.label(role_x + 5, y - 37, role, 13, IVORY);
            if let Some(line) = hand.announcements.iter().rev().find(|line| {
                line.seat == index
                    && (line.street == hand.street || Some(*line) == hand.announcements.last())
            }) {
                use crate::classic::dealer::Verb::*;
                let color = match line.verb {
                    Raise | ThreeBet | Bet => 0xf3bd77,
                    AllIn | AllInCall | SmallBlind | BigBlind => 0xff937e,
                    Call => 0x97d8cd,
                    _ => 0xbacac7,
                };
                let label = line.label(view.zh);
                let size = if self.width(&label, 14) > 118 { 12 } else { 14 };
                self.rect((x - 61) as f32, (y + 25) as f32, 122., 19., 0x0e2027);
                self.center(x, y + 25, &label, size, color);
            }
            let name = if id == 0 { tr("YOU", "你") } else { NAMES[id] };
            self.center(
                x + 20,
                y - 20,
                &format!("{} {name}{}", index + 1, if marked { " ◆" } else { "" }),
                14,
                if lit { NIGHT } else { 0x9da9ad },
            );
            let stack = if out {
                tr("OUT", "已淘汰").into()
            } else if !hand.done && hand.live[index] && tour.chips[id] == 0 {
                "ALL IN".into()
            } else if !hand.live[index] {
                tr("Folded", "已弃牌").into()
            } else {
                money(tour.chips[id])
            };
            self.center(x + 20, y - 5, &stack, 13, if lit { NIGHT } else { MUTE });
            self.center(
                x + 20,
                y + 8,
                &depth(tour.chips[id], hand.bb),
                13,
                if lit { NIGHT } else { MUTE },
            );
            if active && id != 0 {
                self.rect(
                    (x - 61) as f32,
                    (y + 22) as f32,
                    122. * (1. - view.show.think / view.show.budget.max(0.01)).clamp(0., 1.),
                    3.,
                    GOLD,
                );
            }
        }
        let pot = hand.paid.iter().sum::<i32>() + hand.ante;
        self.center(
            320,
            151,
            &format!("{}  {}", tr("POT", "底池"), money(pot)),
            21,
            IVORY,
        );
        for index in 0..5 {
            self.card(
                216 + index as i32 * 43,
                190,
                (index < hand.visible()).then_some(hand.board[index]),
                37,
                50,
            );
        }
        for (index, card) in hand.hole[hero].iter().enumerate() {
            self.card(280 + index as i32 * 41, 246, Some(*card), 36, 48);
        }
        if let Some((seat, amount, age)) = view.show.bet {
            self.chip_flight(seat_position(hand, seat), (320, 177), age / 0.60, amount);
        }
        self.rect(0., 349., 640., 1., EDGE);
        let info = if hand.done {
            let names = hand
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
            let mut result = format!("{}  {}", names, tr("win main pot", "赢得主池"));
            if hand.showdown && hand.main_winners.len() == 1 {
                let seat = hand.main_winners[0];
                let mut cards = hand.board.to_vec();
                cards.extend(hand.hole[seat]);
                let labels = [
                    tr("High card", "高牌"),
                    tr("Pair", "一对"),
                    tr("Two pair", "两对"),
                    tr("Trips", "三条"),
                    tr("Straight", "顺子"),
                    tr("Flush", "同花"),
                    tr("Full house", "葫芦"),
                    tr("Quads", "四条"),
                    tr("Straight flush", "同花顺"),
                ];
                result.push_str(&format!(
                    " · {}",
                    labels[(crate::classic::poker::rank(&cards) >> 20) as usize]
                ));
            }
            result
        } else if hand.ids[hand.actor] == 0 {
            format!(
                "{}   ·   {} {}",
                tr("Your action", "轮到你行动"),
                tr("To call", "需跟注"),
                money(hand.due().min(tour.chips[0]))
            )
        } else {
            format!(
                "{}   ·   {}   {} s",
                NAMES[hand.ids[hand.actor]],
                tr("Thinking", "思考中"),
                (view.show.budget - view.show.think).max(0.).ceil() as u32
            )
        };
        self.center(320, 355, &info, 17, IVORY);
        if hand.done {
            let extra = if let Some(debtor) = hand.debtor {
                format!(
                    "{}  ·  {} −{}",
                    tr("Squid payout", "鱿鱼结算"),
                    NAMES[debtor],
                    money(hand.fee)
                )
            } else if hand.showdown {
                hand.main_winners
                    .iter()
                    .take(2)
                    .map(|&seat| {
                        format!(
                            "{} {}",
                            NAMES[hand.ids[seat]],
                            hand.hole[seat].map(card_text).join(" ")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("  /  ")
            } else {
                tr("Uncontested pot", "其余选手已弃牌").into()
            };
            self.center(320, 383, &extra, 15, MUTE);
            self.button(24, 409, 592, tr("Next hand", "下一手"), true);
        } else {
            let last = hand
                .last
                .map(|(id, action, paid)| {
                    format!(
                        "{}  {}{}",
                        NAMES[id],
                        match action {
                            Move::Fold => tr("folds", "弃牌"),
                            Move::Call if paid == 0 => tr("checks", "过牌"),
                            Move::Call => tr("calls", "跟注"),
                            Move::Raise(_) => tr("raises", "加注至"),
                        },
                        match action {
                            Move::Raise(to) => format!(" {}", money(to)),
                            Move::Call if paid > 0 => format!(" {}", money(paid)),
                            _ => "".into(),
                        }
                    )
                })
                .unwrap_or_else(|| tr("Blinds and ante posted", "盲注和前注已投入底池").into());
            let line = hand
                .announcements
                .last()
                .map(|line| {
                    format!(
                        "{} {}   ·   {}    {}",
                        tr("Seat", "座位"),
                        line.seat + 1,
                        NAMES[hand.ids[line.seat]],
                        line.label(view.zh)
                    )
                })
                .unwrap_or(last);
            self.center(320, 383, &line, 16, GOLD);
            let options = [
                tr("Fold", "弃牌"),
                if hand.ids[hand.actor] == 0 && hand.due() >= tour.chips[0] {
                    tr("Call ALL IN", "全下跟注")
                } else if hand.due() == 0 {
                    tr("Check", "过牌")
                } else {
                    tr("Call", "跟注")
                },
                if hand.may_raise(&tour.chips) {
                    tr("Raise", "加注")
                } else {
                    tr("Raise  —", "加注  —")
                },
            ];
            for (index, option) in options.iter().enumerate() {
                self.button(
                    22 + index as i32 * 201,
                    409,
                    193,
                    option,
                    view.page == Page::Table && hand.ids[hand.actor] == 0 && view.choice == index,
                );
            }
        }
        self.label(
            22,
            453,
            tr(
                "B  Pause     X  Sound     Y / U  Stats",
                "B  暂停     X  音效     Y / U  复盘",
            ),
            14,
            MUTE,
        );
        self.right(
            618,
            453,
            if tour.squid {
                tr("◆  Squid token", "◆  鱿鱼标记")
            } else {
                tr("D  Dealer", "D  庄位")
            },
            14,
            MUTE,
        );
    }
    pub fn art(&mut self, icon: bool) {
        let width = self.pixels.width() as f32;
        let height = self.pixels.height() as f32;
        self.pixels.fill(Color::from_rgba8(12, 43, 47, 255));
        for index in -10..30 {
            let start = index as f32 * 57.;
            self.line(
                &[(start, 0.), (start - height * 0.65, height)],
                2.,
                0x1b4345,
            );
        }
        if icon {
            self.chip(width * 0.5, height * 0.5, height * 0.41);
        } else {
            self.oval(
                width * 0.77,
                height * 0.91,
                width * 0.58,
                height * 0.69,
                BRASS,
            );
            self.oval(
                width * 0.77,
                height * 0.91,
                width * 0.574,
                height * 0.68,
                PANEL,
            );
            self.oval(
                width * 0.77,
                height * 0.91,
                width * 0.55,
                height * 0.62,
                FELT,
            );
            self.chip(width * 0.75, height * 0.53, height * 0.30);
            self.label(64, 94, "S U M M I T    T A B L E", 26, GOLD);
            self.label(57, 154, "巅峰牌桌", 100, IVORY);
            self.label(66, 319, "NO-LIMIT HOLD’EM", 32, GOLD);
            self.line(&[(69., 401.), (445., 401.)], 2., BRASS);
            self.label(68, 434, "27 SEATS   /   ONE CHAMPION", 23, IVORY);
        }
    }
}
pub fn money(value: i32) -> String {
    let s = value.to_string();
    let mut result = String::new();
    for (index, ch) in s.chars().enumerate() {
        if index > 0 && (s.len() - index) % 3 == 0 {
            result.push(',');
        }
        result.push(ch);
    }
    result
}
fn card_text(value: u8) -> String {
    format!(
        "{}{}",
        ["2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"][(value % 13) as usize],
        ["♠", "♥", "♦", "♣"][(value / 13) as usize]
    )
}
