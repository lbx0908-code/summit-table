# Summit Table · 巅峰牌桌 2.1

从首页选择「创建牌桌」或「加入牌桌」。在同一局域网中使用房主的 IPv4 和六位房间码。异地玩家需要在系统中先连接同一 Gizlet 虚拟局域网，使用房主选择的 10.199 开头地址。2 到 9 人同桌，房主占一席，无机器人补位。房主确认开局并发下一手。每次行动 45 秒，超时自动过牌或弃牌。每人 60,000 虚拟筹码，首手盲注 600 / 1,200，大盲另付前注，四手升盲。

「经典续档」继续 0.7.0 锦标赛、战绩和时间余额。「单机模式」提供独立存档的 Vega 单挑、九人决赛桌与 27 人海港赛。新版大厅为中文，经典版支持中文和英文。

## Play on a trusted LAN

Use **创建牌桌** to host or **加入牌桌** to join. Choose the host's private IPv4 interface, share the address and six-digit code privately and wait for 2–9 players, including the host. For a Gizlet virtual LAN, first join the same Gateway in the system and choose the host player's 10.199 address. The host starts the game and deals each hand. Each seat has 45 seconds to act, with an automatic check when free or fold facing a bet. Short connection losses trigger a reconnect attempt while the game remains open. The host closing the room ends play. LAN matches are not saved.

The server listens on the selected IPv4 address on TCP 39267. The protocol is plaintext and the host controls the deck. Use trusted networks and trusted hosts only. Do not forward the game port to the internet. Only your hand and exposed showdown cards are sent to your client. This first LAN release has been exercised with nine seats on one machine. Physical devices and separate hosts on a virtual LAN still need field verification.

There is no web package because hosting a table requires a native TCP listener and selection of a physical or virtual network interface. The Mac-only local test option opens another window over loopback. Both windows are visible to anyone at that computer.

| Action | Gizlet | Default keyboard |
| --- | --- | --- |
| Select a control, change the wager | D-pad | Arrow keys / WASD |
| Enter an on-screen digit, confirm | A | Enter, Space or K |
| Cancel or leave | B | J |
| Sound | X | I |
| Submit address or code, open hand log | Y | U |
| Switch nickname or wager preset | L1 / R1 | Q / E |
| Delete digit or insert virtual LAN prefix | L1 / R1 | Q / E |

The 2.1 lobby and new solo UI are in Chinese. Choose **经典续档** to open the 0.7 tournament with the existing profile and original localization. **单机模式** runs the new heads-up duel, final table and 27-seat tournament with a separate save. After leaving the classic game, launch the app again to return to the LAN menu.

## Classic 0.7 tournament

The tournament starts with 27 seats and 60,000 chips per seat. Three balanced tables narrow to a final table and then heads-up. Every table uses the same betting and showdown engine. Squid tokens are optional. Each podium place earns time credit, with 30 minutes for first, 20 for second and 10 for third. Other finishes cost 10 minutes, paid from the bank first. Existing saves retain their balances and receive the shorter cooldown. All-in calls and raises require an explicit second choice. All-in, winning-hand and net-result panels wait for the player.

## Classic controls

| Action | Gizlet | Default keyboard |
| --- | --- | --- |
| Move focus / change a raise | D-pad | Arrows or WASD |
| Confirm / deal next hand | A | Enter, Space or K |
| Advance the broadcast by one shot | A | Enter, Space or K |
| Toggle sound | X | I |
| Open or close the statistics desk | Y | U |
| Back / pause / exit lobby | B | Backspace or J |

In Classic, set `GIZLET_LANG=en` for English or `zh-CN` for Chinese. With no language setting the game uses Chinese. The input library honors `GIZLET_INPUT_CONFIG` and `GIZLET_SWAP_AB`. `GIZLET_SAVE_DIR` selects the save location. Standalone runs use the user's `.summit-table` directory. A profile lock prevents two processes from spending the same credit. An unreadable save is preserved and reported on standard error.

## Build and release

Install stable Rust, CMake, libclang and Python 3.11+. On macOS use Xcode Command Line Tools, on Windows use MSVC's C++ tools, LLVM and Git Bash. For native Linux desktop builds install the X11, OpenGL and GLFW build prerequisites used in Store CI. The portable font subset is committed.

- `./scripts/dev.sh run` launches the desktop game.
- `./scripts/dev.sh test` runs the rule, persistence and full tournament simulations.
- `./scripts/dev.sh build` builds the release binary for the host.
- `SUMMIT_TEST_PICTURES=dist/views ./scripts/dev.sh test` captures the new LAN screens via real loopback matches. Select the non-sensitive scenes for the Store.
- `./scripts/dev.sh package` packages ARM64 for Gizlet OS. Set `GIZLET_RAYLIB_LIB` to the Runtime 1 raylib build directory. CI builds it on ARM64 Linux.
- `./scripts/dev.sh package aarch64-apple-darwin x86_64-apple-darwin` packages both Mac architectures on a Mac with those rustup targets installed.
- `./scripts/dev.sh package x86_64-pc-windows-msvc` packages Windows from a Windows build host.

Packages are written to `dist/`. `.github/workflows/store-ci.yml` builds each supported platform. A push to `main` publishes to the development channel. The release tag for this version is `v2.1.0`. Check the matching Actions run and Store endpoints before announcing availability.

## Tournament opponents and dealer

The bots estimate equity from public board cards, their own pocket cards and observed betting. The preflop selection accounts for position, prior callers, raises and stack depth. Calling decisions use eligible pots, estimated ranges and tournament risk. Heads-up river calls enumerate every legal opponent holding. Other streets use weighted samples. These are heuristics with targeted hand-history tests. A measured professional win rate would require testing against independent players or a benchmark.

The regression suite replays two no-limit hands from day five of the 2023 Poker Players Championship. In [hand 2](https://github.com/uoftcprg/phh-dataset/blob/main/data/wsop/2023/43/5/00-08-38.phh), James Obst folded Q♠4♠ to Matthew Ashton's four-bet. In [hand 3](https://github.com/uoftcprg/phh-dataset/blob/main/data/wsop/2023/43/5/00-15-36.phh), Talal Shakerchi folded T♠2♦ to a river raise. The multiway sizing and range assumptions draw on [GTO Wizard's multiway analysis](https://blog.gtowizard.com/10-tips-multiway-pots-in-poker/).

Colored seat labels show each player's action and amount. The action line below the table identifies the most recent player and wager. Press X to mute table sounds.

## Player statistics

The game derives VPIP, PFR, preflop 3-bet, flop continuation bet, WTSD and W$SD from the human player's decisions. VPIP and PFR use dealt hands. The 3-bet and continuation-bet rates use legal opportunities. WTSD uses flops seen, including all-in runouts. W$SD includes shares of contested pots. Uncalled returns alone do not count. Definitions follow Poker Copilot's statistics guide at https://pokercopilot.com/poker-statistics and PokerTracker's WTSD/WSD terminology. Rates aggregate counts across hands. Net-chip groups include squid settlement. Tournament history begins with hands dealt in 0.4.0 and is stored locally in the profile.

`src/classic/` preserves the previous tournament, profile and statistics. The new solo and LAN modes use `src/poker.rs` and separate session state. Source and asset rights are recorded in `LICENSE` and `ASSETS.md`.
