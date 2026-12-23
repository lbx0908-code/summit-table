pub(crate) mod net;
pub(crate) mod table;
#[cfg(test)]
mod tests;
mod ui;
use crate::{
    audio::Cue,
    duel::Input,
    poker::{Move, CHIP},
    screen::money,
};
use net::{Intent, Link, Snapshot, NAMES};
use std::net::Ipv4Addr;
use table::View;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Home,
    Network,
    Create,
    Address,
    Code,
    Room,
}
#[derive(Clone, Copy)]
enum Overlay {
    None,
    Raise,
    AllIn(Move),
    Exit,
    Log(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Btn {
    Host,
    Join,
    Solo,
    Online,
    Nick,
    Back,
    Prev,
    Next,
    Refresh,
    Create,
    Digit(char),
    Delete,
    Prefix,
    Continue,
    Start,
    #[cfg(target_os = "macos")]
    LocalSeat,
    Leave,
    Stay,
    Quit,
    Fold,
    Call,
    Raise,
    Minus,
    Plus,
    Min,
    Half,
    Pot,
    Max,
    Bet,
    Confirm,
    Deal,
    Lobby,
    Log,
    Older,
    Newer,
}
struct Control {
    id: Btn,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    label: String,
    enabled: bool,
}
impl Control {
    fn at(id: Btn, x: i32, y: i32, w: i32, h: i32, label: impl Into<String>) -> Self {
        Self {
            id,
            x,
            y,
            w,
            h,
            label: label.into(),
            enabled: true,
        }
    }
    fn when(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        self.enabled
            && (self.x..self.x + self.w).contains(&x)
            && (self.y..self.y + self.h).contains(&y)
    }
}

pub struct App {
    pub active: bool,
    pub exit: bool,
    pub cue: Option<Cue>,
    page: Page,
    overlay: Overlay,
    focus: Btn,
    alias: u8,
    addresses: Vec<Ipv4Addr>,
    index: usize,
    address: String,
    code: String,
    link: Option<Link>,
    snap: Option<Snapshot>,
    prev_table: Option<View>,
    amount: i32,
    pending: bool,
    now: f32,
    age: f32,
    notice: String,
    remaining: f32,
    solo: bool,
}
fn network(ip: Ipv4Addr) -> &'static str {
    if net::gizlet(ip) {
        "Gizlet 虚拟局域网"
    } else if ip.is_loopback() {
        "本机双窗口测试"
    } else {
        "局域网"
    }
}
fn advance_choice(pos: usize, len: usize, forward: bool) -> usize {
    (pos + if forward { 1 } else { len - 1 }) % len
}
fn preset(t: &View, id: usize, btn: Btn) -> i32 {
    let cost = t.players[id].bet + t.due;
    let pool = t.pot + t.due;
    let target = match btn {
        Btn::Min => 0,
        Btn::Half => cost + pool / 2,
        Btn::Pot => cost + pool,
        _ => t.max_raise,
    };
    ((target + CHIP / 2) / CHIP * CHIP).clamp(t.min_raise.unwrap_or(0), t.max_raise)
}
impl App {
    pub fn new(solo: bool) -> Self {
        Self {
            active: true,
            exit: false,
            cue: None,
            page: Page::Home,
            overlay: Overlay::None,
            focus: Btn::Solo,
            alias: (crate::duel::seed() % NAMES.len() as u64) as u8,
            addresses: vec![],
            index: 0,
            address: String::new(),
            code: String::new(),
            link: None,
            snap: None,
            prev_table: None,
            amount: 0,
            pending: false,
            now: 0.,
            age: 0.,
            notice: String::new(),
            remaining: 0.,
            solo,
        }
    }
    pub(crate) fn at_home(&self) -> bool {
        self.active && self.page == Page::Home
    }
    #[cfg(test)]
    pub(crate) fn home_online(&self) -> bool {
        self.at_home() && self.focus == Btn::Online
    }
    pub(crate) fn at_network_menu(&self) -> bool {
        self.active && self.page == Page::Network
    }
    pub(crate) fn return_home(&mut self) {
        self.active = true;
        self.page(Page::Home);
    }
    pub(crate) fn clock(&self) -> f32 {
        self.now
    }
    pub(crate) fn scene(&self) -> Option<(&Snapshot, &View, f32, f32)> {
        let snap = self.snap.as_ref()?;
        Some((snap, snap.table.as_ref()?, self.now, self.age))
    }
    pub(crate) fn prior(&self) -> Option<&View> {
        self.prev_table.as_ref()
    }
    pub(crate) fn render_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.page as u8).hash(&mut h);
        std::mem::discriminant(&self.overlay).hash(&mut h);
        if let Overlay::Log(p) = self.overlay {
            p.hash(&mut h);
        }
        self.focus.hash(&mut h);
        self.alias.hash(&mut h);
        self.index.hash(&mut h);
        self.addresses.len().hash(&mut h);
        if let Some(ip) = self.addresses.get(self.index) {
            ip.octets().hash(&mut h);
        }
        self.address.hash(&mut h);
        self.code.hash(&mut h);
        self.amount.hash(&mut h);
        self.pending.hash(&mut h);
        self.reconnecting().hash(&mut h);
        (self.remaining > 0.0).hash(&mut h);
        if self.remaining > 0.0 {
            self.notice.hash(&mut h);
        }
        if let Some(s) = &self.snap {
            s.you.hash(&mut h);
            s.seconds.hash(&mut h);
            s.aliases.hash(&mut h);
            s.online.hash(&mut h);
            if let Some(t) = &s.table {
                true.hash(&mut h);
                t.number.hash(&mut h);
                t.turn.hash(&mut h);
                t.pot.hash(&mut h);
                t.board.len().hash(&mut h);
                t.actor.hash(&mut h);
                t.done.hash(&mut h);
                t.showdown.hash(&mut h);
                t.champion.hash(&mut h);
                t.log.len().hash(&mut h);
                if self.age < 1.8 {
                    ((self.age * 60.0) as u32).hash(&mut h);
                } else {
                    u32::MAX.hash(&mut h);
                }
            } else {
                false.hash(&mut h);
                ((self.now * 30.0) as u32).hash(&mut h);
            }
        } else {
            ((self.now * 30.0) as u32).hash(&mut h);
        }
        h.finish()
    }
    #[cfg(target_os = "macos")]
    pub fn local_guest(&mut self) -> std::io::Result<()> {
        use std::io::Read;
        let mut digits = [0; 6];
        std::io::stdin().read_exact(&mut digits)?;
        self.address = Ipv4Addr::LOCALHOST.to_string();
        self.connect(Link::join(
            Ipv4Addr::LOCALHOST,
            String::from_utf8_lossy(&digits).to_string(),
            self.alias,
        ));
        Ok(())
    }
    fn info(&mut self, msg: impl Into<String>) {
        self.notice = msg.into();
        self.remaining = 4.;
    }
    fn table(&self) -> Option<&View> {
        self.snap.as_ref()?.table.as_ref()
    }
    fn is_host(&self) -> bool {
        matches!(self.link, Some(Link::Host(_)))
    }
    fn reconnecting(&self) -> bool {
        self.link.as_ref().is_some_and(Link::reconnecting)
    }
    fn my_turn(&self) -> bool {
        !self.pending
            && !self.reconnecting()
            && self
                .snap
                .as_ref()
                .is_some_and(|s| s.table.as_ref().is_some_and(|t| t.actor == Some(s.you)))
    }
    fn normal_focus(&self) -> Btn {
        match self.page {
            Page::Home => Btn::Solo,
            Page::Network => Btn::Host,
            Page::Address | Page::Code => Btn::Digit('1'),
            Page::Create => Btn::Create,
            Page::Room => match self.table() {
                #[cfg(target_os = "macos")]
                None if self.is_host()
                    && self.address == "127.0.0.1"
                    && self.snap.as_ref().is_some_and(|s| s.aliases.len() == 1) =>
                {
                    Btn::LocalSeat
                }
                None if self.is_host() => Btn::Start,
                None => Btn::Leave,
                Some(t) if self.is_host() && t.done => {
                    if t.champion.is_some() {
                        Btn::Lobby
                    } else {
                        Btn::Deal
                    }
                }
                Some(_) if self.my_turn() => Btn::Call,
                _ => Btn::Log,
            },
        }
    }
    fn reset(&mut self) {
        self.overlay = Overlay::None;
        self.focus = self.normal_focus();
    }
    fn page(&mut self, page: Page) {
        self.page = page;
        self.remaining = 0.;
        self.reset();
    }
    fn leave(&mut self) {
        self.link = None;
        self.snap = None;
        self.prev_table = None;
        self.pending = false;
        self.code.clear();
        self.page(Page::Network);
    }
    fn connect(&mut self, result: Result<Link, String>) {
        match result {
            Ok(link) => {
                self.snap = link.snapshot();
                self.prev_table = None;
                self.link = Some(link);
                self.pending = false;
                self.page(Page::Room);
                self.cue = Some(Cue::Check);
            }
            Err(msg) => self.info(msg),
        }
    }
    pub fn tick(&mut self, seconds: f32) {
        self.now += seconds;
        self.age += seconds;
        self.remaining = (self.remaining - seconds).max(0.);
        let Some(link) = &mut self.link else {
            return;
        };
        let was_reconnecting = link.reconnecting();
        let notice = match link.tick() {
            Err(msg) => {
                let again = !self.is_host() && self.snap.is_none();
                self.leave();
                if again {
                    self.page(Page::Code);
                }
                self.info(msg);
                return;
            }
            Ok(notice) => notice,
        };
        let Some(snapshot) = link.snapshot() else {
            return;
        };
        let reconnecting = link.reconnecting();
        let old = self.table();
        let new = snapshot.table.as_ref();
        let changed = old.map(|t| (t.number, t.turn)) != new.map(|t| (t.number, t.turn));
        if changed {
            let cue = match new {
                Some(t) if t.champion.is_some() => Cue::Stage,
                Some(t) if t.done => Cue::Pot,
                Some(t) if old.is_none_or(|last| last.number != t.number) => Cue::Deal,
                Some(t) if old.is_some_and(|last| t.board.len() != last.board.len()) => Cue::Flip,
                Some(t) if t.actor == Some(snapshot.you) => Cue::Check,
                _ => Cue::Chips,
            };
            // Keep only the previous projection for this seat and this hand. Heartbeats
            // and countdown-only snapshots must not restart the table animation.
            self.prev_table = self
                .snap
                .as_mut()
                .and_then(|s| s.table.take())
                .filter(|last| new.is_some_and(|t| last.number == t.number));
            self.cue = Some(cue);
            self.age = 0.;
            self.pending = false;
        } else if self.snap.as_ref().map(|s| s.aliases.len()) != Some(snapshot.aliases.len()) {
            self.cue = Some(Cue::Check);
        }
        self.snap = Some(snapshot);
        let interrupted = notice.is_some() || was_reconnecting != reconnecting;
        if let Some(msg) = notice {
            self.info(msg);
            self.pending = false;
        }
        if reconnecting {
            self.pending = false;
        }
        if (changed || interrupted) && !matches!(self.overlay, Overlay::Exit) {
            self.reset();
        }
    }
    fn command(&mut self, intent: Intent) {
        if self.reconnecting() || self.pending {
            return;
        }
        let Some(link) = self.link.as_mut() else {
            return;
        };
        match link.send(intent) {
            Ok(()) => {
                self.pending = true;
                self.reset();
                self.tick(0.);
            }
            Err(err) => self.info(err),
        }
    }
    fn back(&mut self) {
        match self.overlay {
            Overlay::AllIn(Move::Raise(_)) => {
                self.overlay = Overlay::Raise;
                self.focus = Btn::Bet;
                return;
            }
            Overlay::None => {}
            _ => {
                self.reset();
                return;
            }
        }
        match self.page {
            Page::Home => self.exit = true,
            Page::Network => {
                self.page(Page::Home);
                self.focus = Btn::Online;
            }
            Page::Create => self.page(Page::Network),
            Page::Address => {
                self.page(Page::Network);
                self.focus = Btn::Join;
            }
            Page::Code => {
                self.page(Page::Address);
                self.focus = Btn::Continue;
            }
            Page::Room if self.snap.is_some() => {
                self.overlay = Overlay::Exit;
                self.focus = Btn::Stay;
            }
            Page::Room => self.leave(),
        }
    }
    pub fn typed(&mut self, c: char) {
        match self.page {
            Page::Address if self.address.len() < 15 && (c.is_ascii_digit() || c == '.') => {
                self.address.push(c)
            }
            Page::Code if c.is_ascii_digit() && self.code.len() < 6 => self.code.push(c),
            _ => return,
        }
        self.remaining = 0.;
        if self.page == Page::Code && self.code.len() == 6
            || self.address.parse::<Ipv4Addr>().is_ok() && self.page == Page::Address
        {
            self.focus = Btn::Continue;
        }
    }
    pub fn entering(&self) -> bool {
        matches!(self.page, Page::Address | Page::Code)
    }
    pub fn editing_amount(&self) -> bool {
        matches!(self.overlay, Overlay::Raise)
    }
    pub fn erase(&mut self) {
        if self.page == Page::Code {
            self.code.pop();
        } else {
            self.address.pop();
        }
        self.focus = Btn::Digit('1');
        self.remaining = 0.;
    }
    fn append(&mut self, c: char) {
        let before = self.focus;
        self.typed(c);
        if self.page == Page::Address {
            self.focus = before;
        }
    }
    fn proceed(&mut self) {
        if let Ok(addr) = self.address.parse::<Ipv4Addr>() {
            if net::allowed(addr) {
                if self.page == Page::Address {
                    self.page(Page::Code);
                    self.code.clear();
                } else if self.code.len() == 6 {
                    self.connect(Link::join(addr, self.code.clone(), self.alias));
                } else {
                    self.info("请输入六位房间码");
                }
                return;
            }
        }
        self.info("请填写房主显示的局域网 IPv4 地址");
    }
    fn adjust(&mut self, delta: i32) {
        if let Some(t) = self.table() {
            if let Some(min) = t.min_raise {
                self.amount = (self.amount + delta).clamp(min, t.max_raise);
            }
        }
    }
    fn offer(&mut self, action: Move) {
        if !self.my_turn() {
            return;
        }
        let s = self.snap.as_ref().unwrap();
        let t = s.table.as_ref().unwrap();
        let all = match action {
            Move::Call => t.due == t.players[s.you].chips,
            Move::Raise(v) => v == t.max_raise,
            Move::Fold => false,
        };
        if all {
            self.overlay = Overlay::AllIn(action);
            self.focus = Btn::Stay;
        } else {
            self.command(Intent::Play(t.turn, action));
        }
    }
    fn pick(&mut self, id: Btn) {
        use Btn::*;
        match id {
            Host => {
                self.addresses = net::addresses();
                self.index = 0;
                self.page(Page::Create);
            }
            Join => {
                self.address.clear();
                self.page(Page::Address);
            }
            Online => self.page(Page::Network),
            Solo => {
                if self.solo {
                    self.active = false;
                    self.remaining = 0.;
                } else {
                    self.info("单机存档正在其他窗口使用，仍可联机");
                }
            }
            Nick => {
                self.alias = (self.alias + 1) % NAMES.len() as u8;
            }
            Refresh => {
                self.addresses = net::addresses();
                self.index = 0;
                self.focus = Create;
            }
            Prev | Next => {
                self.index = advance_choice(self.index, self.addresses.len(), id == Next);
                self.focus = Create;
            }
            Create => {
                let ip = self.addresses[self.index];
                self.address = ip.to_string();
                self.connect(Link::host(ip, self.alias));
            }
            Digit(c) => self.append(c),
            Delete => self.erase(),
            Prefix => {
                self.address = "10.199.".to_string();
                self.focus = Digit('1');
            }
            Continue => self.proceed(),
            Back | Leave | Stay => self.back(),
            Quit => self.leave(),
            #[cfg(target_os = "macos")]
            LocalSeat => {
                if let Some(code) = self.link.as_ref().and_then(Link::code) {
                    if spawn_local_seat(code).is_err() {
                        self.info("无法打开第二个窗口，请手动启动另一份游戏");
                    } else {
                        self.info("正在打开本机第二个窗口");
                        self.focus = Start;
                    }
                }
            }
            Start => self.command(Intent::Start),
            Lobby => self.command(Intent::Lobby),
            Log => {
                self.overlay = Overlay::Log(0);
                self.focus = Stay;
            }
            Older | Newer => {
                if let Overlay::Log(offset) = self.overlay {
                    let pages = self.table().map_or(1, |t| t.log.len().div_ceil(9)).max(1);
                    self.overlay =
                        Overlay::Log(advance_choice(offset.min(pages - 1), pages, id == Older));
                }
            }
            Fold => self.offer(Move::Fold),
            Call => self.offer(Move::Call),
            Bet => self.offer(Move::Raise(self.amount)),
            Plus => self.adjust(CHIP),
            Minus => self.adjust(-CHIP),
            Raise | Min | Half | Pot | Max => {
                if self.my_turn() {
                    let s = self.snap.as_ref().unwrap();
                    let t = s.table.as_ref().unwrap();
                    self.amount = preset(t, s.you, if id == Raise { Min } else { id });
                    self.overlay = Overlay::Raise;
                    self.focus = Bet;
                }
            }
            Confirm => {
                if let (Some(t), Overlay::AllIn(action)) = (self.table(), self.overlay) {
                    self.command(Intent::Play(t.turn, action));
                }
            }
            Deal => {
                if let Some(t) = self.table() {
                    self.command(Intent::Next(t.turn));
                }
            }
        }
    }
    pub fn key(&mut self, key: Input) {
        use Input::*;
        if key == Back {
            self.back();
            return;
        }
        let nav = matches!(key, Left | Right | Up | Down);
        let forward = matches!(key, Right | Down | Boost);
        if self.editing_amount() {
            let Some(t) = self.table() else {
                return;
            };
            let step = match key {
                Up => t.bb,
                Down => -t.bb,
                Left => -CHIP,
                Right => CHIP,
                _ => 0,
            };
            if step != 0 {
                self.adjust(step);
                return;
            }
            if matches!(key, Lower | Boost) {
                let id = self.snap.as_ref().unwrap().you;
                let mut sizes = [Btn::Min, Btn::Half, Btn::Pot, Btn::Max].map(|b| preset(t, id, b));
                sizes.sort_unstable();
                self.amount = if forward {
                    sizes
                        .into_iter()
                        .find(|v| *v > self.amount)
                        .unwrap_or(t.max_raise)
                } else {
                    sizes
                        .into_iter()
                        .rev()
                        .find(|v| *v < self.amount)
                        .unwrap_or(sizes[0])
                };
                return;
            }
        }
        if let Overlay::Log(_) = self.overlay {
            if nav {
                self.pick(if forward { Btn::Newer } else { Btn::Older });
            } else if matches!(key, Book | Ok) {
                self.reset();
            }
            return;
        }
        if self.at_network_menu() && matches!(key, Lower | Boost) {
            self.alias = advance_choice(self.alias as usize, NAMES.len(), forward) as u8;
            return;
        }
        if self.page == Page::Create && matches!(key, Left | Right | Lower | Boost) {
            self.pick(if forward { Btn::Next } else { Btn::Prev });
            return;
        }
        if self.entering() {
            if key == Book {
                self.proceed();
                return;
            }
            if key == Lower {
                self.erase();
                return;
            }
            if self.page == Page::Address && key == Boost {
                self.pick(Btn::Prefix);
                return;
            }
        }
        if self.table().is_some() && key == Book && matches!(self.overlay, Overlay::None) {
            self.pick(Btn::Log);
            return;
        }
        if key == Ok {
            if self
                .controls()
                .iter()
                .any(|c| c.id == self.focus && c.enabled)
            {
                self.pick(self.focus);
            } else if self.focus == Btn::Start {
                self.info("请再等一位朋友加入");
            }
            return;
        }
        if !nav {
            return;
        }
        let buttons = self.controls();
        if self.entering() {
            // Keep the disabled decimal cell in the grid: down from 8 must still select 0.
            let pad: Vec<_> = buttons
                .iter()
                .filter(|b| matches!(b.id, Btn::Digit(_) | Btn::Delete | Btn::Continue))
                .collect();
            let n = pad.len();
            let i = pad.iter().position(|b| b.id == self.focus).unwrap_or(0);
            let j = match key {
                Up if i == n - 1 => 9,
                Down if i == n - 1 => 0,
                Up if i < 3 => n - 1,
                Down if i >= 9 => n - 1,
                Up => i - 3,
                Down => (i + 3).min(n - 1),
                _ => advance_choice(i, n, forward),
            };
            let next = if pad[j].enabled {
                j
            } else {
                advance_choice(j, n, key != Left)
            };
            self.focus = pad[next].id;
            return;
        }
        let mut options: Vec<_> = buttons.iter().filter(|b| b.enabled).map(|b| b.id).collect();
        if matches!(self.page, Page::Home | Page::Network) {
            // The secondary return link has its own Back key on keyboard and controller.
            options.retain(|b| *b != Btn::Back);
        }
        if self.page == Page::Create {
            options.retain(|b| !matches!(b, Btn::Prev | Btn::Next));
        }
        if self.table().is_some() && matches!(self.overlay, Overlay::None) {
            options.retain(|b| !matches!(b, Btn::Leave | Btn::Log));
        }
        if options.is_empty() {
            return;
        }
        let i = options.iter().position(|&b| b == self.focus).unwrap_or(0);
        self.focus = options[advance_choice(i, options.len(), forward)];
    }
    fn target(&self, x: i32, y: i32) -> Option<Btn> {
        self.controls()
            .into_iter()
            .find(|b| b.contains(x, y))
            .map(|b| b.id)
    }
    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.target(x, y).is_some()
    }
    pub fn click(&mut self, x: i32, y: i32) {
        if let Some(id) = self.target(x, y) {
            self.pick(id);
        }
    }
    fn controls(&self) -> Vec<Control> {
        use Btn::*;
        let b = Control::at;
        match self.overlay {
            Overlay::Raise => {
                let mut list = vec![
                    b(Minus, 263, 303, 90, 76, "−"),
                    b(Plus, 927, 303, 90, 76, "+"),
                    b(Stay, 263, 640, 360, 76, "返回"),
                    b(Bet, 657, 640, 360, 76, "确认金额"),
                ];
                for (i, (id, label)) in
                    [(Min, "最小"), (Half, "半池"), (Pot, "满池"), (Max, "全下")]
                        .into_iter()
                        .enumerate()
                {
                    list.push(b(id, 263 + 192 * i as i32, 476, 178, 66, label));
                }
                return list;
            }
            Overlay::AllIn(_) | Overlay::Exit => {
                return vec![
                    b(Stay, 277, 566, 342, 78, "取消"),
                    b(
                        if matches!(self.overlay, Overlay::Exit) {
                            Quit
                        } else {
                            Confirm
                        },
                        661,
                        566,
                        342,
                        78,
                        if matches!(self.overlay, Overlay::AllIn(_)) {
                            "确认全下"
                        } else if self.is_host() {
                            "解散牌桌"
                        } else {
                            "离开牌桌"
                        },
                    ),
                ]
            }
            Overlay::Log(_) => {
                let more = self.table().is_some_and(|t| t.log.len() > 9);
                return vec![
                    b(Older, 212, 757, 268, 70, "更早记录").when(more),
                    b(Newer, 508, 757, 268, 70, "较新记录").when(more),
                    b(Stay, 804, 757, 268, 70, "返回"),
                ];
            }
            _ => {}
        }
        match self.page {
            Page::Home => vec![
                b(Solo, 70, 474, 438, 96, "自己玩"),
                b(Online, 70, 592, 438, 96, "真人联网"),
                b(Back, 1074, 54, 138, 54, "J   退出"),
            ],
            Page::Network => vec![
                b(Host, 70, 474, 438, 96, "创建牌桌"),
                b(Join, 70, 592, 438, 96, "加入牌桌"),
                Control::at(
                    Nick,
                    70,
                    716,
                    438,
                    68,
                    format!("昵称    {}", NAMES[self.alias as usize]),
                ),
                b(Back, 1074, 54, 138, 54, "J   返回"),
            ],
            Page::Create => vec![
                b(Prev, 198, 364, 86, 92, "←"),
                b(Next, 996, 364, 86, 92, "→"),
                b(Create, 324, 638, 632, 84, "在此网络建房"),
                b(Refresh, 668, 747, 288, 68, "刷新地址"),
                b(Back, 324, 747, 288, 68, "返回"),
            ],
            Page::Address | Page::Code => {
                let mut list = Vec::new();
                for (i, c) in "123456789.0←".chars().enumerate() {
                    let id = if c == '←' { Delete } else { Digit(c) };
                    list.push(
                        Control::at(
                            id,
                            679 + (i % 3) as i32 * 143,
                            277 + (i / 3) as i32 * 101,
                            129,
                            85,
                            if c == '←' {
                                "删除".to_owned()
                            } else {
                                c.to_string()
                            },
                        )
                        .when(c != '.' || self.page == Page::Address),
                    );
                }
                if self.page == Page::Address {
                    list.push(b(Prefix, 175, 584, 418, 70, "填入虚拟网前缀  10.199."));
                }
                list.push(b(Back, 175, 707, 418, 76, "返回"));
                list.push(b(
                    Continue,
                    679,
                    707,
                    415,
                    76,
                    if self.page == Page::Address {
                        "下一步"
                    } else {
                        "加入牌桌"
                    },
                ));
                list
            }
            Page::Room => {
                let Some(s) = &self.snap else {
                    return vec![b(Leave, 440, 648, 400, 75, "取消连接")];
                };
                let Some(t) = &s.table else {
                    let mut buttons = vec![b(
                        Leave,
                        164,
                        733,
                        370,
                        74,
                        if self.is_host() {
                            "解散牌桌"
                        } else {
                            "离开牌桌"
                        },
                    )];
                    #[cfg(target_os = "macos")]
                    if self.is_host() && self.address == "127.0.0.1" && s.aliases.len() < 9 {
                        return vec![
                            b(Leave, 164, 733, 253, 74, "解散牌桌"),
                            b(LocalSeat, 437, 733, 335, 74, "本机再开一窗"),
                            b(Start, 792, 733, 324, 74, "开始比赛").when(s.aliases.len() >= 2),
                        ];
                    }
                    if self.is_host() {
                        buttons.push(
                            b(
                                Start,
                                591,
                                733,
                                525,
                                74,
                                if s.aliases.len() >= 2 {
                                    "开始比赛"
                                } else {
                                    "等待朋友入座"
                                },
                            )
                            .when(s.aliases.len() >= 2),
                        );
                    }
                    return buttons;
                };
                let mut buttons = vec![
                    b(Log, 924, 16, 182, 56, "U  本手记录"),
                    b(Leave, 1120, 16, 136, 56, "J  离开"),
                ];
                if self.my_turn() {
                    buttons.push(b(Fold, 30, 856, 397, 72, "弃牌").when(t.due > 0));
                    let call = if t.due == 0 {
                        "过牌".into()
                    } else if t.due == t.players[s.you].chips {
                        format!("全下跟注 {}", money(t.due))
                    } else {
                        format!("跟注 {}", money(t.due))
                    };
                    buttons.push(Control::at(Call, 441, 856, 397, 72, call));
                    buttons.push(
                        b(
                            Raise,
                            852,
                            856,
                            397,
                            72,
                            if t.due + t.players[s.you].bet > 0 {
                                "加注"
                            } else {
                                "下注"
                            },
                        )
                        .when(t.min_raise.is_some()),
                    );
                } else if t.done && s.you == 0 {
                    buttons.push(b(
                        if t.champion.is_some() { Lobby } else { Deal },
                        840,
                        847,
                        404,
                        86,
                        if t.champion.is_some() {
                            "返回房间再来一场"
                        } else {
                            "下一手"
                        },
                    ));
                }
                buttons
            }
        }
    }
}

// Only spawned on an explicit button press in a loopback lobby. Do not put room codes into arguments.
#[cfg(target_os = "macos")]
fn spawn_local_seat(code: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut command = Command::new(std::env::current_exe()?);
    if std::env::args().any(|s| s == "--smoke-lan") {
        command.arg("--smoke-lan");
    }
    let mut child = command.arg("--local-seat").stdin(Stdio::piped()).spawn()?;
    let result = child
        .stdin
        .take()
        .ok_or(std::io::ErrorKind::BrokenPipe)?
        .write_all(code.as_bytes());
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    result
}

#[cfg(target_os = "macos")]
impl App {
    pub fn finished_smoke(&self) -> bool {
        self.table().is_some_and(|t| {
            t.done && t.showdown && t.board.len() == 5 && t.players.iter().all(|p| p.hole.is_some())
        })
    }
    /// Opt-in, loopback-only window check, using the same UI actions as local testing.
    pub fn smoke_step(&mut self, frame: usize, guest: bool) -> Result<(), String> {
        if frame > 460 {
            return Err("LAN window deadline".into());
        }
        if !guest {
            match frame {
                1 => self.key(Input::Down),
                2 => self.key(Input::Ok),
                3 if self.at_network_menu() => self.key(Input::Ok),
                4 => {
                    self.index = self
                        .addresses
                        .iter()
                        .position(|ip| ip.is_loopback())
                        .ok_or("No loopback")?;
                    self.pick(Btn::Create);
                }
                7 => {
                    if !self.is_host() || self.address != "127.0.0.1" {
                        return Err("Local table unavailable".into());
                    }
                    self.pick(Btn::LocalSeat);
                }
                _ => {}
            }
            if self
                .snap
                .as_ref()
                .is_some_and(|s| s.aliases.len() == 2 && s.table.is_none())
            {
                self.pick(Btn::Start);
            }
        }
        if self.my_turn() && self.age > 0.15 {
            self.pick(Btn::Call);
        }
        if self.finished_smoke() && self.age > if guest { 0.25 } else { 0.8 } {
            println!("LAN window passed, guest={guest}, two distinct seats reached showdown");
            self.exit = true;
        }
        Ok(())
    }
}
