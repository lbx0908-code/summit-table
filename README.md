# 巅峰牌桌 · 海港邀请赛 2.3.0

从海港酒店选择「自己玩」或「真人联网」。两种玩法共享人物牌桌、立体筹码、发牌、翻牌和结算动画。主窗口内按 J 或返回键可以回到上一级。

## 自己玩

选择九人决赛桌、Vega 单挑或 27 人海港赛。27 人海港赛由三张牌桌开始，其他桌由电脑推进，随后合桌，最后进入冠军单挑。需要中途离开时，按 J 选择「保存并回酒店」。再按 J 返回首页，切到联网时保留单机牌局。

## 真人联网

2 到 9 人，房主占一席，开局后锁定座位。房主和朋友使用相同版本，连接同一可信局域网，或先在系统中加入同一个 Gizlet 虚拟局域网。房主选「创建牌桌」，左右切换至可达地址，建房后私下分享该 IPv4 及六位房间码。朋友选「加入牌桌」，入座后由房主开局和发下一手。每人 60,000 枚虚拟筹码，盲注从 600 / 1,200 开始，大盲另付前注，每四手升盲。每次行动 45 秒，超时能过牌就过牌，否则弃牌。房主离开会解散牌桌，联网牌局不存档。

Mac 本机试打可在创建牌桌时按左键选「本机双窗口测试」，建房后选「本机再开一窗」。两边均可独立操作。实际多人对战请每人使用自己的设备。

## Harbor Invitational

Choose 自己玩 for solo or 真人联网 for a human table. Multiplayer seats 2–9 people including the host, over a trusted private IPv4 LAN or a preconnected Gizlet virtual LAN. The host shares the selected address and six-digit code privately. The protocol uses plaintext TCP 39267. Only use trusted networks and hosts. Do not forward the game port to the internet. Physical handheld and multi-device play still require field testing. No web package is included because hosting requires native network sockets. The main UI is in Chinese.

| 操作 | 掌机 | 默认键盘 |
| --- | --- | --- |
| 移动、调整金额 | 方向键 | 方向键或 WASD |
| 选择与确认 | A | 回车、空格或 K |
| 暂停、返回或离开 | B | J |
| 排名、行动记录、提交地址 | Y | U |
| 切换昵称和金额档位 | L1 / R1 | Q / E |
| 切换声音 | X | I |

## 进度与兼容

所有牌局使用同一张海港人物红桌。沿用 2.1 单机存档。全新进度会尝试读取兼容的普通多桌赛事副本。旧档原件保留，特殊规则、历史与时间余额不迁入新进度。联机比赛不写入单机存档。

All playable modes share the red Harbor table. The 2.1 save location is preserved. Compatible unfinished tournaments are copied only to an empty profile. Special rules, completed history and time credits are not transferred. The UI honors `GIZLET_INPUT_CONFIG` and `GIZLET_SWAP_AB`. Saves follow `GIZLET_SAVE_DIR` when supplied by the launcher.

## Build and release

Install stable Rust, CMake, libclang and Python 3.11+. On macOS use Xcode Command Line Tools, on Windows use MSVC's C++ tools, LLVM and Git Bash. For native Linux desktop builds install the X11, OpenGL and GLFW build prerequisites used in Store CI. The portable font subset is committed.

- `./scripts/dev.sh run` launches the desktop game.
- `./scripts/dev.sh test` runs the rule, persistence and full tournament simulations.
- `./scripts/dev.sh build` builds the release binary for the host.
- `SUMMIT_TEST_PICTURES=dist/views ./scripts/dev.sh test` captures the new LAN screens via real loopback matches. Select the non-sensitive scenes for the Store.
- `./scripts/dev.sh package` packages ARM64 for Gizlet OS. Set `GIZLET_RAYLIB_LIB` to the Runtime 1 raylib build directory. CI builds it on ARM64 Linux.
- `./scripts/dev.sh package aarch64-apple-darwin x86_64-apple-darwin` packages both Mac architectures on a Mac with those rustup targets installed.
- `./scripts/dev.sh package x86_64-pc-windows-msvc` packages Windows from a Windows build host.

Packages are written to `dist/`. `.github/workflows/store-ci.yml` builds each supported platform. A push to `main` publishes to the development channel. The stable tag for this version is `v2.3.0`. Check the matching Actions run and Store endpoints before announcing availability.

## Tournament opponents and dealer

The bots estimate equity from public board cards, their own pocket cards and observed betting. The preflop selection accounts for position, prior callers, raises and stack depth. Calling decisions use eligible pots, estimated ranges and tournament risk. Heads-up river calls enumerate every legal opponent holding. Other streets use weighted samples. These are heuristics with targeted hand-history tests. A measured professional win rate would require testing against independent players or a benchmark.

The regression suite replays two no-limit hands from day five of the 2023 Poker Players Championship. In [hand 2](https://github.com/uoftcprg/phh-dataset/blob/main/data/wsop/2023/43/5/00-08-38.phh), James Obst folded Q♠4♠ to Matthew Ashton's four-bet. In [hand 3](https://github.com/uoftcprg/phh-dataset/blob/main/data/wsop/2023/43/5/00-15-36.phh), Talal Shakerchi folded T♠2♦ to a river raise. The multiway sizing and range assumptions draw on [GTO Wizard's multiway analysis](https://blog.gtowizard.com/10-tips-multiway-pots-in-poker/).

Colored seat labels show each player's action and amount. The action line below the table identifies the most recent player and wager. Press X to mute table sounds.

## Presentation and performance

`src/harbor.rs` handles input, mode selection and dirty-frame keys. `src/screen/finals/frame.rs` prepares the player’s view. `src/screen/finals.rs` presents every game on the same Harbor stage with pre-baked backdrops, cached chip sprites, fast scanline fades and perspective card rendering. On Gizlet OS, the canvas scales to the native handheld resolution (`640×480` on R36S, `960×720` on 1024×768 panels) while desktop builds render at `1280×960`. Static frames skip redundant redraws and texture uploads, and solo career saves flush on a background worker thread so disk `fsync` does not stall frames. The legacy data module exists for import only. Asset credits are in `ASSETS.md`.
