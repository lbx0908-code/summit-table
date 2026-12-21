//! One authoritative host. Bound every frame and queue, and never send a Hand or a deck.
use super::table::{Table, View};
use crate::poker::Move;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[cfg(windows)]
#[path = "windows.rs"]
mod windows;

pub const PORT: u16 = 39267;
const VERSION: u16 = 1;
const MAX_FRAME: usize = 32768;
const TURN_SECS: u64 = 45;
const HEARTBEAT: Duration = Duration::from_secs(1);
const LOST: Duration = Duration::from_secs(9);
pub const NAMES: [&str; 12] = [
    "海风", "青松", "白鲸", "星河", "岛屿", "灯塔", "银杏", "落日", "飞鱼", "流云", "微光", "礁石",
];

pub fn gizlet(ip: Ipv4Addr) -> bool {
    matches!(ip.octets(), [10, 199, 1..=255, 1..=254])
}
pub fn allowed(ip: Ipv4Addr) -> bool {
    ip.is_private()
        || ip.is_link_local()
        || ip == Ipv4Addr::LOCALHOST
        || matches!(ip.octets(), [100, 64..=127, _, _])
}

/// A TUN interface is often point-to-point. Do not require multicast or a broadcast flag.
pub fn addresses() -> Vec<Ipv4Addr> {
    let mut list = Vec::new();
    #[cfg(unix)]
    unsafe {
        // getifaddrs owns the list until freeifaddrs. Only read non-null AF_INET entries.
        let mut head = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) == 0 {
            let mut ptr = head;
            while let Some(entry) = ptr.as_ref() {
                let addr = entry.ifa_addr;
                if !addr.is_null()
                    && (*addr).sa_family as i32 == libc::AF_INET
                    && entry.ifa_flags & libc::IFF_UP as u32 != 0
                {
                    let ip = Ipv4Addr::from(
                        (*addr.cast::<libc::sockaddr_in>())
                            .sin_addr
                            .s_addr
                            .to_ne_bytes(),
                    );
                    if allowed(ip) && !ip.is_loopback() && !list.contains(&ip) {
                        list.push(ip);
                    }
                }
                ptr = entry.ifa_next;
            }
            libc::freeifaddrs(head);
        }
    }
    #[cfg(windows)]
    for ip in windows::addresses() {
        if allowed(ip) && !ip.is_loopback() && !list.contains(&ip) {
            list.push(ip);
        }
    }
    list.sort_by_key(|&ip| (gizlet(ip), ip.is_link_local(), ip));
    list.push(Ipv4Addr::LOCALHOST);
    list
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Snapshot {
    pub you: usize,
    pub aliases: Vec<u8>,
    pub online: Vec<bool>,
    pub table: Option<View>,
    pub seconds: u8,
}
impl Snapshot {
    pub fn name(&self, id: usize) -> String {
        format!("{}·{}", id + 1, NAMES[self.aliases[id] as usize])
    }
    fn valid(&self) -> bool {
        let n = self.aliases.len();
        if !(2..=9).contains(&n)
            || self.you == 0
            || self.you >= n
            || self.online.len() != n
            || !self.online[self.you]
            || !self.online[0]
            || self.aliases.iter().any(|&n| n as usize >= NAMES.len())
        {
            return false;
        }
        let Some(t) = &self.table else {
            return true;
        };
        let chips = |v: i32| (0..=540_000).contains(&v);
        t.players.len() == n
            && t.button < n
            && t.players[t.button].in_hand
            && t.players.iter().filter(|p| p.in_hand).count() >= 2
            && t.players.iter().enumerate().all(|(id, p)| {
                let visible = p.in_hand && (id == self.you || (t.showdown && t.done && p.live));
                p.hole.is_some() == visible && (!p.live || p.in_hand)
            })
            && (!t.showdown || (t.done && t.board.len() == 5))
            && t.actor.is_none_or(|id| {
                t.players
                    .get(id)
                    .is_some_and(|p| p.in_hand && p.live && p.chips > 0)
            })
            && t.actor.is_none_or(|id| id < n)
            && t.champion.is_none_or(|id| id < n)
            && t.done == t.actor.is_none()
            && matches!(t.board.len(), 0 | 3 | 4 | 5)
            && t.board.iter().all(|&c| c < 52)
            && chips(t.pot)
            && chips(t.due)
            && chips(t.ante)
            && t.bb > 0
            && chips(t.bb)
            && chips(t.max_raise)
            && t.min_raise.is_none_or(|m| m > 0 && m <= t.max_raise)
            && t.log.len() <= 128
            && t.log.iter().all(|s| s.len() <= 256)
            && t.players.iter().all(|p| {
                chips(p.chips)
                    && chips(p.bet)
                    && chips(p.award)
                    && chips(p.net.saturating_abs())
                    && p.note.len() <= 100
                    && p.hole.is_none_or(|h| h.iter().all(|&c| c < 52))
            })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Request {
    Join {
        version: u16,
        alias: u8,
        code: String,
        identity: [u8; 16],
    },
    Play {
        turn: u64,
        action: Move,
    },
    Ping,
}
#[derive(Serialize, Deserialize)]
enum Response {
    State(Snapshot),
    Refused(String),
    Notice(String),
}
#[derive(Clone, Copy)]
pub enum Intent {
    Start,
    Play(u64, Move),
    Next(u64),
    Lobby,
}

struct Wire {
    socket: TcpStream,
    input: Vec<u8>,
    output: Vec<u8>,
    last: Instant,
}
impl Wire {
    fn new(socket: TcpStream) -> io::Result<Self> {
        socket.set_nonblocking(true)?;
        socket.set_nodelay(true)?;
        Ok(Self {
            socket,
            input: Vec::new(),
            output: Vec::new(),
            last: Instant::now(),
        })
    }
    fn flush(&mut self) -> io::Result<()> {
        while !self.output.is_empty() {
            match self.socket.write(&self.output) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    self.output.drain(..n);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
    fn send(&mut self, value: &impl Serialize) -> io::Result<()> {
        let frame = serde_json::to_vec(value)?;
        if frame.len() > MAX_FRAME || self.output.len() + frame.len() > MAX_FRAME * 2 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.output.extend(frame);
        self.output.push(b'\n');
        self.flush()
    }
    fn read<T: serde::de::DeserializeOwned>(&mut self, limit: usize) -> io::Result<Option<T>> {
        self.flush()?;
        loop {
            if let Some(n) = self.input.iter().position(|&ch| ch == b'\n') {
                if n > limit {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let packet = serde_json::from_slice(&self.input[..n])?;
                self.input.drain(..=n);
                self.last = Instant::now();
                return Ok(Some(packet));
            }
            if self.input.len() > limit {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut buf = [0; 4096];
            match self.socket.read(&mut buf) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.input.extend(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }
}

struct Seat {
    alias: u8,
    identity: [u8; 16],
    link: Option<u64>,
}
struct Peer {
    link: u64,
    wire: Wire,
    address: Ipv4Addr,
}

pub(super) struct Host {
    listener: TcpListener,
    code: String,
    serial: u64,
    peers: Vec<Peer>,
    seats: Vec<Seat>,
    table: Option<Table>,
    dirty: bool,
    sent: Instant,
    since: Instant,
    failures: Vec<(Ipv4Addr, Instant)>,
}
impl Drop for Host {
    fn drop(&mut self) {
        for peer in &mut self.peers {
            let _ = peer.wire.send(&Response::Refused("房主已解散牌桌".into()));
        }
    }
}
impl Host {
    fn bind(addr: SocketAddrV4, alias: u8) -> Result<Self, String> {
        if !allowed(*addr.ip()) || alias as usize >= NAMES.len() {
            return Err("请选择局域网地址".into());
        }
        let listener = TcpListener::bind(addr).map_err(|e| {
            if e.kind() == io::ErrorKind::AddrInUse {
                "该地址已有牌桌，请加入或换个地址"
            } else {
                "地址不可用，请刷新网络列表"
            }
        })?;
        listener.set_nonblocking(true).map_err(|_| "无法启动房间")?;
        let code = format!(
            "{:06}",
            getrandom::u32().map_err(|_| "无法生成房间码")? % 1_000_000
        );
        let now = Instant::now();
        Ok(Self {
            listener,
            code,
            serial: 0,
            peers: vec![],
            seats: vec![Seat {
                alias,
                identity: [0; 16],
                link: Some(0),
            }],
            table: None,
            dirty: true,
            sent: now,
            since: now,
            failures: vec![],
        })
    }
    fn seat(&self, link: u64) -> Option<usize> {
        self.seats.iter().position(|s| s.link == Some(link))
    }
    fn offline(&mut self, link: u64) {
        if let Some(id) = self.seat(link) {
            if self.table.is_none() {
                self.seats.remove(id);
            } else {
                self.seats[id].link = None;
            }
            self.dirty = true;
        }
    }
    fn admit(&mut self, peer: &Peer, req: Request) -> Result<(), String> {
        let Request::Join {
            version,
            alias,
            code,
            identity,
        } = req
        else {
            return Err("请先加入牌桌".into());
        };
        if version != VERSION || alias as usize >= NAMES.len() {
            return Err("版本不一致，请使用同一版游戏".into());
        }
        self.failures
            .retain(|(_, when)| when.elapsed() < Duration::from_secs(30));
        if self.failures.len() >= 128
            || self
                .failures
                .iter()
                .filter(|(ip, _)| *ip == peer.address)
                .count()
                >= 6
        {
            return Err("输入错误次数过多，请稍后再试".into());
        }
        if code != self.code {
            self.failures.push((peer.address, Instant::now()));
            return Err("房间码不正确，请重新输入".into());
        }
        if let Some(id) = self.seats.iter().position(|s| s.identity == identity) {
            if id == 0 {
                return Err("无法加入此座位".into());
            }
            if let Some(old) = self.seats[id].link {
                self.peers.retain(|p| p.link != old);
            }
            self.seats[id].link = Some(peer.link);
        } else {
            if self.table.is_some() {
                return Err("已经开赛，请等待本场结束".into());
            }
            if self.seats.len() >= 9 {
                return Err("牌桌已满，最多 9 人".into());
            }
            self.seats.push(Seat {
                alias,
                identity,
                link: Some(peer.link),
            });
        }
        self.dirty = true;
        Ok(())
    }
    fn apply(&mut self, id: usize, command: Intent) -> Result<(), String> {
        if id != 0 && !matches!(command, Intent::Play(..)) {
            return Err("仅房主可操作".into());
        }
        match command {
            Intent::Start if self.table.is_none() && (2..=9).contains(&self.seats.len()) => {
                self.table = Some(Table::new(self.seats.len())?)
            }
            Intent::Play(turn, action) => self
                .table
                .as_mut()
                .ok_or("尚未开赛")?
                .act(id, turn, action)?,
            Intent::Next(turn) => self.table.as_mut().ok_or("尚未开赛")?.next(turn)?,
            Intent::Lobby
                if self
                    .table
                    .as_ref()
                    .is_some_and(|t| t.view(0).champion.is_some()) =>
            {
                self.table = None;
                self.seats.retain(|s| s.link.is_some());
            }
            _ => return Err("等待至少两位玩家入座".into()),
        }
        self.dirty = true;
        self.since = Instant::now();
        Ok(())
    }
    fn remaining(&self) -> u8 {
        TURN_SECS.saturating_sub(self.since.elapsed().as_secs()) as u8
    }
    fn snapshot(&self, id: usize) -> Snapshot {
        Snapshot {
            you: id,
            aliases: self.seats.iter().map(|s| s.alias).collect(),
            online: self.seats.iter().map(|s| s.link.is_some()).collect(),
            table: self.table.as_ref().map(|t| t.view(id)),
            seconds: self.remaining(),
        }
    }
    fn receive(&mut self, peer: &mut Peer) -> bool {
        let id = self.seat(peer.link);
        if peer.wire.last.elapsed()
            > if id.is_none() {
                Duration::from_secs(5)
            } else {
                LOST
            }
        {
            return false;
        }
        let req = match peer.wire.read::<Request>(1024) {
            Ok(Some(r)) => r,
            Ok(None) => return true,
            Err(_) => return false,
        };
        if let Some(id) = id {
            match req {
                Request::Ping => true,
                Request::Play { turn, action } => {
                    match self.apply(id, Intent::Play(turn, action)) {
                        Ok(()) => true,
                        Err(msg) => peer.wire.send(&Response::Notice(msg)).is_ok(),
                    }
                }
                Request::Join { .. } => false,
            }
        } else if let Err(msg) = self.admit(peer, req) {
            let _ = peer.wire.send(&Response::Refused(msg));
            false
        } else {
            true
        }
    }
    fn tick(&mut self) -> Result<(), String> {
        for _ in 0..8 {
            match self.listener.accept() {
                Ok((socket, addr)) => {
                    if self.peers.len() >= 20 {
                        continue;
                    }
                    let std::net::IpAddr::V4(address) = addr.ip() else {
                        continue;
                    };
                    if !allowed(address) {
                        continue;
                    }
                    if let Ok(wire) = Wire::new(socket) {
                        self.serial += 1;
                        self.peers.push(Peer {
                            link: self.serial,
                            wire,
                            address,
                        });
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => return Err("网络连接中断，请检查房主网络".into()),
            }
        }
        // One request per link per frame. A reconnect replaces a specific transport, never a seat by name.
        let mut pending = std::mem::take(&mut self.peers);
        for mut p in pending.drain(..) {
            if self.receive(&mut p) {
                self.peers.push(p);
            } else {
                self.offline(p.link);
            }
        }
        if self.remaining() == 0 {
            if let Some(view) = self.table.as_ref().map(|t| t.view(0)) {
                if let Some(id) = view.actor {
                    self.apply(
                        id,
                        Intent::Play(
                            view.turn,
                            if view.due == 0 {
                                Move::Call
                            } else {
                                Move::Fold
                            },
                        ),
                    )?;
                }
            }
        }
        if self.dirty || self.sent.elapsed() >= HEARTBEAT {
            self.sent = Instant::now();
            self.dirty = false;
            let mut pending = std::mem::take(&mut self.peers);
            for mut p in pending.drain(..) {
                if let Some(id) = self.seat(p.link) {
                    if p.wire.send(&Response::State(self.snapshot(id))).is_err() {
                        self.offline(p.link);
                        continue;
                    }
                }
                self.peers.push(p);
            }
        }
        Ok(())
    }
}

/// TCP setup happens outside the render loop. A temporary network loss retains the in-memory seat identity.
pub(super) struct Guest {
    address: SocketAddrV4,
    hello: Request,
    wire: Option<Wire>,
    connecting: Option<Receiver<io::Result<Wire>>>,
    retry: Instant,
    ping: Instant,
    snapshot: Option<Snapshot>,
    lost: Option<Instant>,
}
impl Guest {
    fn new(addr: SocketAddrV4, code: String, alias: u8) -> Result<Self, String> {
        if !allowed(*addr.ip()) || code.len() != 6 || !code.bytes().all(|c| c.is_ascii_digit()) {
            return Err("请输入局域网地址和六位房间码".into());
        }
        let mut identity = [0; 16];
        getrandom::fill(&mut identity).map_err(|_| "无法生成本次入座信息")?;
        let now = Instant::now();
        Ok(Self {
            address: addr,
            hello: Request::Join {
                version: VERSION,
                alias,
                code,
                identity,
            },
            wire: None,
            connecting: None,
            retry: now,
            ping: now,
            snapshot: None,
            lost: None,
        })
    }
    fn lost(&mut self) -> Result<(), String> {
        self.wire = None;
        self.connecting = None;
        if self.snapshot.is_none() {
            return Err("未连上房主，请检查地址、网络和防火墙".into());
        }
        self.lost.get_or_insert_with(Instant::now);
        self.retry = Instant::now() + Duration::from_millis(900);
        Ok(())
    }
    fn tick(&mut self) -> Result<Option<String>, String> {
        if self
            .lost
            .is_some_and(|t| t.elapsed() > Duration::from_secs(42))
        {
            return Err("未能重连，房主可能已解散牌桌".into());
        }
        if self.wire.is_none() {
            if let Some(rx) = &self.connecting {
                match rx.try_recv() {
                    Ok(Ok(mut wire)) => {
                        self.connecting = None;
                        if wire.send(&self.hello).is_err() {
                            self.lost()?;
                        } else {
                            self.wire = Some(wire);
                            self.ping = Instant::now();
                        }
                    }
                    Ok(Err(e)) => {
                        if self.snapshot.is_none() {
                            return Err(match e.kind() {
                                io::ErrorKind::PermissionDenied => {
                                    "系统未允许局域网访问，请检查应用权限".into()
                                }
                                io::ErrorKind::ConnectionRefused => {
                                    "连接被拒绝，请确认房主已建房且地址正确".into()
                                }
                                io::ErrorKind::TimedOut => {
                                    "连接超时，请检查网络和房主防火墙".into()
                                }
                                _ => format!(
                                    "无法连接，请检查网络与地址（系统错误 {}）",
                                    e.raw_os_error().unwrap_or(0)
                                ),
                            });
                        }
                        self.lost()?;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    _ => self.lost()?,
                }
            } else if Instant::now() >= self.retry {
                let (tx, rx) = mpsc::channel();
                let addr = self.address;
                std::thread::Builder::new()
                    .name("table-connect".into())
                    .spawn(move || {
                        let stream =
                            TcpStream::connect_timeout(&addr.into(), Duration::from_secs(4))
                                .and_then(Wire::new);
                        let _ = tx.send(stream);
                    })
                    .map_err(|_| "暂时无法建立连接")?;
                self.connecting = Some(rx);
            }
            return Ok(None);
        }
        let wire = self.wire.as_mut().unwrap();
        if wire.last.elapsed() > LOST
            || (self.ping.elapsed() >= HEARTBEAT && wire.send(&Request::Ping).is_err())
        {
            self.lost()?;
            return Ok(None);
        }
        if self.ping.elapsed() >= HEARTBEAT {
            self.ping = Instant::now();
        }
        let mut notice = None;
        for _ in 0..12 {
            match wire.read::<Response>(MAX_FRAME) {
                Ok(Some(Response::State(s))) => {
                    if !s.valid() {
                        return Err("房主发来的牌面无效".into());
                    }
                    self.snapshot = Some(s);
                    self.lost = None;
                }
                Ok(Some(Response::Refused(msg))) => return Err(clean(&msg)),
                Ok(Some(Response::Notice(msg))) => notice = Some(clean(&msg)),
                Ok(None) => break,
                Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                    return Err("连接的应用版本不兼容".into())
                }
                Err(e) if self.snapshot.is_none() && e.kind() == io::ErrorKind::ConnectionReset => {
                    return Err("连接被重置，请检查房主地址、局域网权限和防火墙".into());
                }
                Err(_) => {
                    self.lost()?;
                    break;
                }
            }
        }
        Ok(notice)
    }
}
fn clean(msg: &str) -> String {
    msg.chars().filter(|c| !c.is_control()).take(36).collect()
}

pub(super) enum Link {
    Host(Box<Host>),
    Guest(Box<Guest>),
}
impl Link {
    pub fn host(ip: Ipv4Addr, alias: u8) -> Result<Self, String> {
        Ok(Self::Host(Box::new(Host::bind(
            SocketAddrV4::new(ip, PORT),
            alias,
        )?)))
    }
    pub fn join(ip: Ipv4Addr, code: String, alias: u8) -> Result<Self, String> {
        Ok(Self::Guest(Box::new(Guest::new(
            SocketAddrV4::new(ip, PORT),
            code,
            alias,
        )?)))
    }
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Host(h) => Some(&h.code),
            _ => None,
        }
    }
    pub fn reconnecting(&self) -> bool {
        matches!(self,Self::Guest(g) if g.lost.is_some())
    }
    pub fn tick(&mut self) -> Result<Option<String>, String> {
        match self {
            Self::Host(h) => {
                h.tick()?;
                Ok(None)
            }
            Self::Guest(g) => g.tick(),
        }
    }
    pub fn snapshot(&self) -> Option<Snapshot> {
        match self {
            Self::Host(h) => Some(h.snapshot(0)),
            Self::Guest(g) => g.snapshot.clone(),
        }
    }
    pub fn send(&mut self, cmd: Intent) -> Result<(), String> {
        match self {
            Self::Host(h) => h.apply(0, cmd),
            Self::Guest(g) => {
                let Intent::Play(turn, action) = cmd else {
                    return Err("请等待房主操作".into());
                };
                if g.lost.is_some() {
                    return Err("正在重连".into());
                }
                if g.wire
                    .as_mut()
                    .ok_or("正在连接")?
                    .send(&Request::Play { turn, action })
                    .is_err()
                {
                    g.lost()?;
                    return Err("连接中断，请重连后确认本次操作".into());
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests;
