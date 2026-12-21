use super::*;
use crate::art::*;
use crate::objects::{stack, Camera, Deck};
use crate::poker::{rank, small_blind};
const NAVY: u32 = 0x101924;
const BRASS: u32 = 0xa88352;
const BLACK: u32 = 0x070f18;
const PALE: u32 = 0xc2cec9;
const CAM: Camera = Camera {
    zoom: 1.,
    slide: 0.,
};

fn fit(c: &Painter, s: &str, max: i32, size: u16) -> u16 {
    let w = c.measure(s, size, false);
    if w <= max {
        size
    } else {
        (size as i32 * max / w).max(12) as u16
    }
}
fn value(n: i32) -> String {
    format!("{}{}", if n > 0 { "+" } else { "" }, money(n))
}
fn rule(c: &mut Painter, x: f32, y: f32, w: f32) {
    c.rect(x, y, w, 1.5, BRASS, 170);
}
fn title(c: &mut Painter, x: i32, y: i32, text: &str) {
    c.emblem(x as f32 + 23., (y - 10) as f32, 23., GOLD);
    c.text(x + 64, y, text, 25, LIGHT);
}
fn panel(c: &mut Painter, head: &str, sub: &str) {
    c.rect(0., 0., 1280., 960., BLACK, 130);
    c.plaque(108., 86., 1064., 788., BRASS, NAVY, 255);
    title(c, 168, 168, head);
    c.right(1112, 168, sub, 23, PALE);
    rule(c, 168., 206., 944.);
}
impl App {
    pub fn draw(&self, c: &mut Painter, d: &Deck) {
        match self.page {
            Page::Home => self.home(c, d),
            Page::Create => self.create(c),
            Page::Address | Page::Code => self.pad(c),
            Page::Room => {
                if let Some(s) = &self.snap {
                    if let Some(t) = &s.table {
                        self.play(c, d, s, t);
                    } else {
                        self.lobby(c, s);
                    }
                } else {
                    panel(c, "正在连接", "LAN   /   GIZLET OS");
                    c.emblem(640., 342., 55., GOLD);
                    c.mid(640, 485, "等待房主回应", 42, LIGHT);
                    c.mid(640, 545, &self.address, 32, PALE);
                }
            }
        }
        if !matches!(self.overlay, Overlay::None) {
            self.dialog(c);
        }
        for button in self.controls() {
            self.button(c, &button);
        }
        if self.remaining > 0. || self.reconnecting() {
            let text = if self.reconnecting() {
                "连接中断，正在尝试回到原座位"
            } else {
                &self.notice
            };
            c.plaque(139., 10., 1002., 68., RED, 0x471f2b, 255);
            c.mid(640, 55, text, fit(c, text, 953, 26), CREAM);
        }
    }
    fn button(&self, c: &mut Painter, control: &Control) {
        let Control {
            x,
            y,
            w,
            h,
            id,
            enabled,
            label,
        } = control;
        let (x, y, w, h) = (*x, *y, *w, *h);
        let highlight = self.focus == *id && *enabled;
        let negative = matches!(id, Btn::Quit | Btn::Fold | Btn::Confirm);
        let (line, bg, fg) = if !enabled {
            (0x334047, 0x162029, 0x7e8a90)
        } else if highlight && negative {
            (0xffba95, 0x9d3941, CREAM)
        } else if highlight {
            (LIGHT, 0xd99c4e, 0x241c17)
        } else if negative {
            (0xa76656, 0x36212b, 0xffbda4)
        } else {
            (0x716851, 0x192531, CREAM)
        };
        c.plaque(x as f32, y as f32, w as f32, h as f32, line, bg, 255);
        if highlight {
            c.fade(
                x + 6,
                y + 4,
                w - 12,
                h - 12,
                if negative { 0xe87363 } else { 0xffe9ae },
                211,
                0,
                false,
            );
        }
        let size = fit(
            c,
            label,
            w - 22,
            if h < 67 {
                23
            } else if w <= 150 {
                32
            } else {
                30
            },
        );
        c.mid(
            x + w / 2,
            y + h / 2 + size as i32 * 35 / 100,
            label,
            size,
            fg,
        );
    }
    fn home(&self, c: &mut Painter, d: &Deck) {
        c.fade(0, 0, 1030, 960, BLACK, 246, 10, true);
        c.fade(0, 554, 1280, 406, BLACK, 0, 225, false);
        title(c, 82, 99, "S U M M I T    T A B L E     /     2.1");
        c.text(76, 276, "巅峰牌桌", 101, LIGHT);
        c.text(84, 353, "局域网对战", 46, CREAM);
        c.rect(85., 391., 65., 4., GOLD, 255);
        rule(c, 161., 392., 350.);
        for (i, card) in [51, 24, 36].into_iter().enumerate() {
            let shift = i as f32 - 1.;
            let sway = (self.now * 0.9 + shift).sin() * 3.;
            d.card(
                c,
                CAM,
                card,
                900. + shift * 111.,
                545. + shift.abs() * 27. + sway,
                176.,
                226.,
                shift * 0.24,
                1.,
                0.,
                false,
            );
        }
        c.mid(909, 782, "2 至 9 人   /   真人单桌锦标赛", 29, LIGHT);
        c.mid(909, 831, "同一局域网或 Gizlet 虚拟局域网", 24, CREAM);
        c.text(
            84,
            921,
            "方向键选择    ·    确认入座    ·    Q / E 切换昵称",
            21,
            QUIET,
        );
        c.right(1200, 921, "仅使用虚拟筹码", 21, QUIET);
    }
    fn create(&self, c: &mut Painter) {
        let ip = self.addresses[self.index];
        panel(
            c,
            "创建牌桌",
            &format!(
                "选择网络    {:02}  /  {:02}",
                self.index + 1,
                self.addresses.len()
            ),
        );
        c.mid(640, 294, network(ip), 40, LIGHT);
        c.display(640, 431, &ip.to_string(), 58, CREAM);
        let tip = if net::gizlet(ip) {
            "请朋友先在系统中加入同一个 Gizlet 虚拟局域网"
        } else if ip.is_loopback() {
            "只限本机。用另一个窗口加入，其他设备无法连接。"
        } else {
            "让朋友接入同一局域网，选择他们能访问的地址。"
        };
        c.mid(640, 523, tip, 26, CREAM);
        c.mid(
            640,
            575,
            "左右切换地址    ·    建房后显示六位房间码",
            23,
            PALE,
        );
    }
    fn pad(&self, c: &mut Painter) {
        let ip = self.page == Page::Address;
        panel(
            c,
            "加入牌桌",
            if ip {
                "01    /    房主地址"
            } else {
                "02    /    六位房间码"
            },
        );
        c.text(
            175,
            307,
            if ip {
                "房主的 IPv4 地址"
            } else {
                "房间码"
            },
            30,
            LIGHT,
        );
        c.plaque(175., 346., 418., 98., BRASS, BLACK, 255);
        let field = if ip { &self.address } else { &self.code };
        let shown = if field.is_empty() {
            if ip {
                "例如 192.168.1.8"
            } else {
                "输入六位数字"
            }
        } else {
            field
        };
        c.mid(
            384,
            409,
            shown,
            fit(c, shown, 389, if field.is_empty() { 29 } else { 41 }),
            if field.is_empty() { 0x91a3ab } else { CREAM },
        );
        if ip {
            c.text(175, 505, "虚拟局域网请先在系统中", 25, PALE);
            c.text(175, 546, "加入房主所在的网络。", 25, PALE);
        } else {
            c.text(175, 516, "目标地址", 24, PALE);
            c.text(175, 568, &self.address, 32, CREAM);
            c.text(175, 638, "请向房主询问本次房间码。", 23, PALE);
        }
        c.mid(
            640,
            838,
            "键盘或方向键输入    ·    Q 删除    ·    U 继续",
            22,
            QUIET,
        );
    }
    fn lobby(&self, c: &mut Painter, s: &Snapshot) {
        let total = s.aliases.len();
        let host = s.you == 0;
        panel(
            c,
            "海港私人牌桌",
            &format!("已入座   {} / 9    ·    你是 {} 号", total, s.you + 1),
        );
        c.text(
            166,
            273,
            if host {
                "分享房主地址"
            } else {
                "已连接房主"
            },
            24,
            GOLD,
        );
        c.text(
            166,
            339,
            &self.address,
            fit(c, &self.address, 486, 41),
            CREAM,
        );
        let ip = self.address.parse().unwrap_or(Ipv4Addr::LOCALHOST);
        c.text(166, 396, network(ip), 24, MINT);
        if let Some(code) = self.link.as_ref().and_then(Link::code) {
            c.text(166, 501, "房间码    /    仅分享给朋友", 23, PALE);
            c.text(
                164,
                587,
                &code
                    .chars()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(" "),
                61,
                LIGHT,
            );
        } else {
            c.text(166, 504, "你的昵称", 24, PALE);
            c.text(166, 578, &s.name(s.you), 50, LIGHT);
        }
        c.text(166, 664, "60,000 起始筹码    ·    每 4 手升盲", 22, PALE);
        c.rect(627., 250., 1.5, 432., BRASS, 153);
        for i in 0..9 {
            let y = 274 + i as i32 * 49;
            if i == s.you {
                c.rect(660., (y - 31) as f32, 448., 44., GOLD, 24);
            }
            let color = if i == s.you {
                GOLD
            } else if i < total {
                CREAM
            } else {
                0x8d9fa7
            };
            c.text(686, y, &format!("{:02}", i + 1), 22, color);
            c.text(
                762,
                y,
                if i < total {
                    NAMES[s.aliases[i] as usize]
                } else {
                    "空位"
                },
                24,
                color,
            );
            if i < total {
                c.right(
                    1088,
                    y,
                    match (i == 0, i == s.you) {
                        (true, true) => "房主 · 你",
                        (true, false) => "房主",
                        (false, true) => "已入座 · 你",
                        _ => "已入座",
                    },
                    22,
                    if i == s.you { GOLD } else { MINT },
                );
            }
        }
        if !host {
            c.mid(850, 781, "等待房主开始比赛", 28, GOLD);
        }
        c.mid(
            640,
            849,
            "房主也占一席    ·    开赛后锁定座位    ·    仅在可信网络使用",
            21,
            PALE,
        );
    }
    fn play(&self, c: &mut Painter, d: &Deck, s: &Snapshot, t: &View) {
        c.rect(0., 0., 1280., 960., BLACK, 161);
        // A brass rail around a felt table. Rotate the ring so my seat stays at the bottom.
        for (w, h, tint) in [
            (622., 347., 0x060a10),
            (613., 342., 0x926439),
            (611., 340., 0x3a211c),
            (590., 324., 0xd3a467),
            (585., 319., 0x041e20),
            (577., 312., 0x10403d),
            (517., 272., 0x15574e),
            (515., 270., 0x104741),
        ] {
            c.oval(640., 459., w, h, tint, 255);
        }
        c.rect(0., 0., 1280., 89., BLACK, 247);
        rule(c, 0., 88., 1280.);
        title(
            c,
            32,
            53,
            &format!(
                "第 {:02} 手    /    {} 人在桌",
                t.number,
                t.players.iter().filter(|p| p.in_hand).count()
            ),
        );
        let blinds = format!(
            "盲注 {} / {}    前注 {}",
            money(small_blind(t.bb)),
            money(t.bb),
            money(t.ante)
        );
        c.mid(648, 54, &blinds, fit(c, &blinds, 492, 24), CREAM);
        const PLACES: [(i32, i32); 8] = [
            (143, 552),
            (143, 307),
            (290, 165),
            (523, 154),
            (757, 154),
            (990, 165),
            (1137, 307),
            (1137, 552),
        ];
        let slots: &[usize] = match t.players.len() {
            2 => &[3],
            3 => &[2, 5],
            4 => &[1, 3, 6],
            5 => &[1, 2, 5, 6],
            6 => &[0, 1, 3, 6, 7],
            7 => &[0, 1, 2, 5, 6, 7],
            8 => &[0, 1, 2, 3, 5, 6, 7],
            _ => &[0, 1, 2, 3, 4, 5, 6, 7],
        };
        for (offset, &slot) in slots.iter().enumerate() {
            let id = (s.you + 1 + offset) % t.players.len();
            let p = &t.players[id];
            let (mut x, y) = PLACES[slot];
            if slot == 3 && !slots.contains(&4) {
                x = 640;
            }
            let active = t.actor == Some(id);
            let win = p.award > 0;
            let edge = if active {
                LIGHT
            } else if win {
                MINT
            } else if p.live {
                BRASS
            } else {
                0x43525a
            };
            let bg = if active {
                0x593819
            } else if win {
                0x0c3d35
            } else {
                NAVY
            };
            c.plaque((x - 108) as f32, (y - 51) as f32, 216., 106., edge, bg, 255);
            let name = s.name(id);
            let fg = if p.live || win { LIGHT } else { 0x9daaaa };
            c.text(x - 94, y - 18, &name, 24, fg);
            let mark = if !s.online[id] {
                "离线"
            } else if id == t.button {
                "庄"
            } else if id == 0 {
                "房主"
            } else {
                ""
            };
            c.right(
                x + 94,
                y - 18,
                mark,
                20,
                if !s.online[id] { RED } else { GOLD },
            );
            c.text(
                x - 94,
                y + 13,
                &money(p.chips),
                24,
                if p.live { CREAM } else { QUIET },
            );
            let note = if active {
                format!("行动中  {} 秒", s.seconds)
            } else if win {
                format!("{} +{}", p.note, money(p.award))
            } else if p.note.is_empty() && p.bet > 0 {
                format!("投入 {}", money(p.bet))
            } else {
                p.note.clone()
            };
            c.text(
                x - 94,
                y + 43,
                &note,
                fit(c, &note, 189, 21),
                if win {
                    MINT
                } else if active {
                    LIGHT
                } else {
                    PALE
                },
            );
            if active {
                c.rect(
                    (x - 100) as f32,
                    (y + 49) as f32,
                    200. * s.seconds as f32 / 45.,
                    4.,
                    GOLD,
                    255,
                );
            }
            if p.live && (p.hole.is_some() || !t.done) {
                for j in 0..2 {
                    let side = if j == 0 { -1. } else { 1. };
                    let turn = if p.hole.is_some() { 1. } else { 0. };
                    d.card(
                        c,
                        CAM,
                        p.hole.unwrap_or([0; 2])[j],
                        x as f32 + side * 34.,
                        (y + 102) as f32,
                        62.,
                        72.,
                        side * 0.055,
                        turn,
                        0.,
                        win,
                    );
                }
            }
        }
        let pot = format!("底池   {}", money(t.pot));
        c.mid(640, 365, &pot, 35, LIGHT);
        for x in [439., 841.] {
            stack(
                c,
                CAM,
                x,
                362.,
                19.,
                (t.pot / 16000 + 2).min(8) as usize,
                1,
                0.,
                0.2,
            );
        }
        for i in 0..5 {
            let x = 640. + (i as f32 - 2.) * 130.;
            if let Some(&id) = t.board.get(i) {
                d.card(c, CAM, id, x, 467., 116., 124., 0., 1., 0., false);
            } else {
                c.plaque(x - 55., 405., 110., 123., 0x36736a, 0x0d3936, 210);
                c.emblem(x, 466., 18., 0x286158);
            }
        }
        let hero = &t.players[s.you];
        let stage = if let Some(id) = t.champion {
            format!("{}  获得冠军", s.name(id))
        } else if t.done {
            if t.showdown {
                "摊牌结算    /    U 查看分池".into()
            } else {
                "其余玩家弃牌，本手结束".into()
            }
        } else {
            format!(
                "{}    ·    {} 人在局",
                match t.board.len() {
                    3 => "翻牌",
                    4 => "转牌",
                    5 => "河牌",
                    _ => "翻牌前",
                },
                t.players.iter().filter(|p| p.live).count()
            )
        };
        c.mid(640, 578, &stage, 25, if t.done { LIGHT } else { PALE });
        if let Some(hole) = hero.hole {
            for (i, card) in hole.into_iter().enumerate() {
                let side = if i == 0 { -1. } else { 1. };
                let flip = if t.turn == 1 {
                    smooth(self.age / 0.35)
                } else {
                    1.
                };
                d.card(
                    c,
                    CAM,
                    card,
                    640. + side * 76.,
                    695.,
                    136.,
                    155.,
                    side * 0.075,
                    flip,
                    0.,
                    hero.award > 0,
                );
            }
        } else {
            c.mid(640, 702, "已淘汰 · 观战中", 28, PALE);
        }
        let status = if hero.live && t.board.len() >= 3 {
            let mut cards = t.board.clone();
            if let Some(h) = hero.hole {
                cards.extend(h);
            }
            [
                "高牌",
                "一对",
                "两对",
                "三条",
                "顺子",
                "同花",
                "葫芦",
                "四条",
                "同花顺",
            ][(rank(&cards) >> 20) as usize]
        } else {
            &hero.note
        };
        c.plaque(
            804.,
            624.,
            217.,
            142.,
            if self.my_turn() { LIGHT } else { BRASS },
            NAVY,
            255,
        );
        c.text(823, 663, &format!("你 · {} 号", s.you + 1), 24, LIGHT);
        if s.you == t.button {
            c.right(998, 663, "庄", 22, GOLD);
        }
        c.text(823, 711, &money(hero.chips), 32, CREAM);
        c.text(823, 749, status, fit(c, status, 182, 22), MINT);
        c.plaque(259., 624., 217., 142., BRASS, NAVY, 255);
        c.text(
            278,
            663,
            if t.done {
                "本手净变化"
            } else {
                "本轮投入"
            },
            23,
            QUIET,
        );
        c.text(
            278,
            711,
            &if t.done {
                value(hero.net)
            } else {
                money(hero.bet)
            },
            29,
            if t.done && hero.net < 0 { RED } else { CREAM },
        );
        c.text(
            278,
            749,
            if s.you == 0 {
                "你是房主"
            } else {
                "联机对战"
            },
            21,
            GOLD,
        );
        c.fade(0, 762, 1280, 52, BLACK, 0, 255, false);
        c.rect(0., 814., 1280., 146., BLACK, 255);
        if self.my_turn() {
            c.text(
                36,
                823,
                &format!("轮到你    ·    {} 秒", s.seconds),
                26,
                if s.seconds <= 10 { RED } else { GOLD },
            );
            if let Some(line) = t.log.last() {
                c.mid(637, 822, line, fit(c, line, 570, 23), CREAM);
            }
            c.right(
                1244,
                822,
                if t.due == 0 {
                    "超时自动过牌"
                } else {
                    "超时自动弃牌"
                },
                21,
                QUIET,
            );
        } else if t.done {
            let winners = t
                .players
                .iter()
                .enumerate()
                .filter(|(_, p)| p.award > 0)
                .map(|(id, _)| s.name(id))
                .collect::<Vec<_>>();
            let result = if let Some(id) = t.champion {
                format!("本场冠军    {}", s.name(id))
            } else if winners.len() == 1 {
                format!("{}   赢得 {}", winners[0], money(t.pot))
            } else {
                format!("{} 位玩家分得底池", winners.len())
            };
            c.text(44, 874, &result, 31, LIGHT);
            c.text(44, 920, "U 查看行动、主池、边池及退款", 22, PALE);
            if s.you != 0 {
                c.right(
                    1238,
                    888,
                    if t.champion.is_some() {
                        "等待房主返回房间"
                    } else {
                        "等待房主发下一手"
                    },
                    26,
                    GOLD,
                );
            }
        } else {
            let wait = if self.pending {
                "正在同步…".into()
            } else if let Some(id) = t.actor {
                format!("等待 {} 行动    ·    {} 秒", s.name(id), s.seconds)
            } else {
                "等待结算".into()
            };
            c.mid(640, 861, &wait, 32, LIGHT);
            if let Some(line) = t.log.last() {
                c.mid(640, 920, line, fit(c, line, 1090, 26), PALE);
            }
        }
    }
    fn dialog(&self, c: &mut Painter) {
        c.rect(0., 0., 1280., 960., 0x020610, 179);
        let s = self.snap.as_ref().unwrap();
        match self.overlay {
            Overlay::None => {}
            Overlay::Raise => {
                let t = self.table().unwrap();
                let p = &t.players[s.you];
                c.plaque(195., 145., 890., 646., GOLD, NAVY, 255);
                c.mid(
                    640,
                    238,
                    &format!("本轮下注至    ·    剩余 {} 秒", s.seconds),
                    32,
                    LIGHT,
                );
                c.display(640, 366, &money(self.amount), 64, GOLD);
                let more = self.amount - p.bet;
                c.mid(
                    640,
                    432,
                    &format!(
                        "再投入  {}    ·    剩余筹码  {}",
                        money(more),
                        money(p.chips - more)
                    ),
                    25,
                    CREAM,
                );
                c.mid(
                    640,
                    594,
                    "左右调整 100    ·    上下调整一个大盲    ·    Q / E 切换档位",
                    22,
                    QUIET,
                );
            }
            Overlay::Exit | Overlay::AllIn(_) => {
                c.plaque(205., 248., 870., 470., GOLD, NAVY, 255);
                let (head, body) = if matches!(self.overlay, Overlay::Exit) {
                    if self.is_host() {
                        ("解散牌桌？", "所有玩家都会离开，联机进度不会保存。".into())
                    } else {
                        ("离开牌桌？", "主动离开后，本场无法重新入座。".into())
                    }
                } else {
                    let chips = self.table().unwrap().players[s.you].chips;
                    (
                        "确认全下？",
                        format!(
                            "将再投入全部 {} 筹码    ·    剩余 {} 秒",
                            money(chips),
                            s.seconds
                        ),
                    )
                };
                c.mid(640, 365, head, 43, LIGHT);
                c.mid(640, 463, &body, 26, CREAM);
            }
            Overlay::Log(page) => {
                let t = self.table().unwrap();
                let pages = t.log.len().div_ceil(9).max(1);
                panel(
                    c,
                    "本手记录",
                    &format!(
                        "最近行动在上    ·    {}/{}    ·    {}",
                        page + 1,
                        pages,
                        if t.done {
                            "本手结束".into()
                        } else {
                            format!("剩余 {} 秒", s.seconds)
                        }
                    ),
                );
                for (i, line) in t.log.iter().rev().skip(page * 9).take(9).enumerate() {
                    let y = 265 + i as i32 * 52;
                    c.text(
                        220,
                        y,
                        &format!("{:02}", t.log.len() - page * 9 - i),
                        22,
                        QUIET,
                    );
                    c.text(
                        331,
                        y,
                        line,
                        fit(c, line, 730, 25),
                        if i == 0 { LIGHT } else { CREAM },
                    );
                }
                c.mid(
                    640,
                    726,
                    "记录页不暂停行动计时    ·    U 返回牌桌",
                    21,
                    PALE,
                );
            }
        }
    }
}
