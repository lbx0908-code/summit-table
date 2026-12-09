# Summit Table · 巅峰牌桌

A controller-first, offline no-limit Texas hold’em freezeout for Gizlet R36S and R36MAX2. Designed for people who want a tournament they can pause mid-hand. Rust, raylib 6, Gizlet device-input, tiny-skia and fontdue render the same 640 × 480 logical screen on each platform.

## Game

The tournament starts with 27 seats and 60,000 chips per seat. Three balanced tables narrow to a final table and then heads-up. Every table uses the same betting and showdown engine. Squid tokens are optional. Each podium place earns time credit, with 30 minutes for first, 20 for second and 10 for third. Other finishes cost 10 minutes, paid from the bank first. Existing saves retain their balances and receive the shorter cooldown. All-in calls and raises require an explicit second choice. All-in, winning-hand and net-result panels wait for the player.

## Controls

| Action | Gizlet | Default keyboard |
| --- | --- | --- |
| Move focus / change a raise | D-pad | Arrows or WASD |
| Confirm / deal next hand | A | Enter, Space or K |
| Advance the broadcast by one shot | A | Enter, Space or K |
| Toggle sound | X | I |
| Open or close the statistics desk | Y | U |
| Back / pause / exit lobby | B | Backspace or J |

Set `GIZLET_LANG=en` for English or `zh-CN` for Chinese. With no language setting the game uses Chinese. The input library honors `GIZLET_INPUT_CONFIG` and `GIZLET_SWAP_AB`. `GIZLET_SAVE_DIR` selects the save location. Standalone runs use the user's `.summit-table` directory. A profile lock prevents two processes from spending the same credit. An unreadable save is preserved and reported on standard error.

## Build and release

Install stable Rust, CMake, libclang and Python 3.11+. On macOS use Xcode Command Line Tools, on Windows use MSVC's C++ tools, LLVM and Git Bash. For native Linux desktop builds install the X11, OpenGL and GLFW build prerequisites used in Store CI. The portable font subset is committed.

- `./scripts/dev.sh run` launches the desktop game.
- `./scripts/dev.sh test` runs the rule, persistence and full tournament simulations.
- `./scripts/dev.sh build` builds the release binary for the host.
- `./scripts/dev.sh run --capture store` regenerates the icon, cover and three screenshots using a seeded actual game.
- `./scripts/dev.sh package` packages ARM64 for Gizlet OS. Set `GIZLET_RAYLIB_LIB` to the Runtime 1 raylib build directory. CI builds it on ARM64 Linux.
- `./scripts/dev.sh package aarch64-apple-darwin x86_64-apple-darwin` packages both Mac architectures on a Mac with those rustup targets installed.
- `./scripts/dev.sh package x86_64-pc-windows-msvc` packages Windows from a Windows build host.

Packages are written to `dist/`. `.github/workflows/store-ci.yml` builds each supported platform. A push to `main` publishes to the development channel. The release tag for this version is `v0.6.0`. Check the matching Actions run and Store endpoints before announcing availability.

## Tournament opponents and dealer

The bots estimate equity from public board cards, their own pocket cards and observed betting. The preflop selection accounts for position, prior callers, raises and stack depth. Calling decisions use eligible pots, estimated ranges and tournament risk. Heads-up river calls enumerate every legal opponent holding. Other streets use weighted samples. These are heuristics with targeted hand-history tests. A measured professional win rate would require testing against independent players or a benchmark.

The regression suite replays two no-limit hands from day five of the 2023 Poker Players Championship. In [hand 2](https://github.com/uoftcprg/phh-dataset/blob/main/data/wsop/2023/43/5/00-08-38.phh), James Obst folded Q♠4♠ to Matthew Ashton's four-bet. In [hand 3](https://github.com/uoftcprg/phh-dataset/blob/main/data/wsop/2023/43/5/00-15-36.phh), Talal Shakerchi folded T♠2♦ to a river raise. The multiway sizing and range assumptions draw on [GTO Wizard's multiway analysis](https://blog.gtowizard.com/10-tips-multiway-pots-in-poker/).

Colored seat labels show each player's action and amount. The action line below the table identifies the most recent player and wager. Press X to mute table sounds.

## Player statistics

The game derives VPIP, PFR, preflop 3-bet, flop continuation bet, WTSD and W$SD from the human player's decisions. VPIP and PFR use dealt hands. The 3-bet and continuation-bet rates use legal opportunities. WTSD uses flops seen, including all-in runouts. W$SD includes shares of contested pots. Uncalled returns alone do not count. Definitions follow Poker Copilot's statistics guide at https://pokercopilot.com/poker-statistics and PokerTracker's WTSD/WSD terminology. Rates aggregate counts across hands. Net-chip groups include squid settlement. Tournament history begins with hands dealt in 0.4.0 and is stored locally in the profile.

`src/poker.rs` contains the engine and bots, `src/profile.rs` the bank and saves, `src/screen.rs` the screens. Source and asset rights are recorded in `LICENSE` and `ASSETS.md`.
