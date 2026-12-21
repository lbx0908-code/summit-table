use super::*;
use crate::art::*;
const PANEL: u32 = 0x16141d;
const BRASS: u32 = 0xa88352;
const BLACK: u32 = 0x080910;
const PALE: u32 = 0xc2cec9;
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
    c.plaque(108., 86., 1064., 788., BRASS, PANEL, 255);
    title(c, 168, 168, head);
    c.right(1112, 168, sub, 23, PALE);
    rule(c, 168., 206., 944.);
}
impl App {
    pub fn draw(&self, c: &mut Painter) {
        match self.page {
            Page::Home | Page::Network => self.hotel(c),
            Page::Create => self.create(c),
            Page::Address | Page::Code => self.pad(c),
            Page::Room => {
                if let Some(s) = &self.snap {
                    if let Some(t) = &s.table {
                        self.footer(c, s, t);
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
            let (x, width) = if self.table().is_some() {
                (112, 792)
            } else {
                (139, 1002)
            };
            c.plaque(x as f32, 10., width as f32, 68., RED, 0x471f2b, 255);
            c.mid(x + width / 2, 55, text, fit(c, text, width - 44, 26), CREAM);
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
        if matches!(id, Btn::Solo | Btn::Online | Btn::Host | Btn::Join) {
            Self::hotel_choice(c, control, highlight);
            return;
        }
        if matches!(id, Btn::Fold | Btn::Call | Btn::Raise) {
            c.button(x, y, w, label, highlight, *enabled);
            return;
        }
        let negative = matches!(id, Btn::Quit | Btn::Confirm);
        let (line, bg, fg) = if !enabled {
            (0x334047, 0x162029, 0x7e8a90)
        } else if highlight && negative {
            (0xffba95, 0x9d3941, CREAM)
        } else if highlight {
            (LIGHT, 0xe8a449, 0x281304)
        } else if negative {
            (0xa76656, 0x36212b, 0xffbda4)
        } else {
            (0x9c7750, 0x1b1920, CREAM)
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
    fn hotel(&self, c: &mut Painter) {
        let network = self.at_network_menu();
        c.emblem(91., 83., 30., GOLD);
        c.letters(142, 91, "S U M M I T    T A B L E", 24, GOLD, true);
        c.text(
            65,
            279,
            if network {
                "真人联网"
            } else {
                "巅峰牌桌"
            },
            101,
            LIGHT,
        );
        if network {
            c.text(70, 352, "2 至 9 人    ·    私人牌桌", 34, CREAM);
        } else {
            c.text(69, 353, "海港邀请赛", 45, CREAM);
        }
        c.rect(70., 393., 60., 3., GOLD, 250);
        c.rect(140., 394., 316., 1., GOLD, 122);
        c.text(
            72,
            865,
            if network {
                "↑ ↓  选择    Enter  确认    Q / E  切换昵称"
            } else {
                "↑ ↓  选择    Enter  确认"
            },
            22,
            CREAM,
        );
        c.right(
            1212,
            899,
            if network {
                "同一局域网或 Gizlet 虚拟局域网"
            } else {
                "仅使用虚拟筹码"
            },
            22,
            GOLD,
        );
        c.right(
            1212,
            930,
            concat!("SUMMIT TABLE    ·    ", env!("CARGO_PKG_VERSION")),
            16,
            QUIET,
        );
    }
    fn hotel_choice(c: &mut Painter, button: &Control, focused: bool) {
        let (x, y, w, h) = (button.x, button.y, button.w, button.h);
        let (edge, fill, fg, detail) = if focused {
            (LIGHT, 0xe8a449, 0x281304, 0x63330d)
        } else {
            (BRASS, 0x1b1920, CREAM, GOLD)
        };
        c.plaque(x as f32, y as f32, w as f32, h as f32, edge, fill, 235);
        if focused {
            c.fade(x + 7, y + 4, w - 14, h - 14, 0xffe6a2, 224, 0, false);
            c.rect(
                (x + 12) as f32,
                (y + h - 4) as f32,
                (w - 24) as f32,
                2.,
                LIGHT,
                196,
            );
        }
        let cy = (y + h / 2) as f32;
        let cx = (x + 42) as f32;
        c.polygon(
            &[(cx, cy - 9.), (cx + 7., cy), (cx, cy + 9.), (cx - 7., cy)],
            detail,
            255,
        );
        c.text(x + 79, y + h / 2 + 12, &button.label, 35, fg);
        let end = (x + w - 40) as f32;
        c.line(
            &[(end - 6., cy - 10.), (end + 4., cy), (end - 6., cy + 10.)],
            3.,
            detail,
            255,
        );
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
    fn footer(&self, c: &mut Painter, s: &Snapshot, t: &View) {
        c.fade(0, 790, 1280, 58, BLACK, 0, 252, false);
        c.rect(0., 848., 1280., 112., BLACK, 255);
        if self.my_turn() {
            c.text(
                36,
                830,
                &format!("轮到你    ·    {} 秒", s.seconds),
                26,
                if s.seconds <= 10 { RED } else { GOLD },
            );
            if let Some(line) = t.log.last() {
                c.mid(637, 829, line, fit(c, line, 570, 23), CREAM);
            }
            c.right(
                1244,
                829,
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
            let net = t.players[s.you].net;
            c.text(35, 833, &result, 27, LIGHT);
            c.text(35, 891, "本手净变化", 21, QUIET);
            c.text(179, 893, &value(net), 32, if net >= 0 { MINT } else { RED });
            c.text(35, 929, "U  查看行动、主池、边池及退款", 20, QUIET);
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
                c.plaque(195., 145., 890., 646., GOLD, PANEL, 255);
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
                c.plaque(205., 248., 870., 470., GOLD, PANEL, 255);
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
