# Summit Table

Invite 1–8 friends to a single-table no-limit hold’em tournament. The host plays too, for a total of 2–9 players. Empty seats stay empty. Play down to heads-up and win all the virtual chips to take the title.

Choose 自己玩 (Solo) or 真人联网 (Multiplayer) in the Harbor hotel. All matches use the Harbor red felt, seated characters, perspective camera, card animations and chip stacks. Version 2.3.0 adds pre-baked backdrops, cached chip sprites, dirty-frame skipping, native handheld resolution scaling and background career saves for smoother frame pacing while preserving the same visuals. The UI is in Chinese. Multiple clients and frame-time benchmarks were verified on one Mac. Cross-device and handheld field testing remains open.

## Start a table

1. Use the same game version and join the same trusted LAN. For a Gizlet virtual LAN, first connect everyone to the same virtual network in system settings. The game does not set up the network for you.
2. The host selects **创建牌桌** (Create table), uses left or right to choose an IPv4 address everyone can reach and selects **在此网络建房** (Host on this network). Share the **host’s IPv4 address and six-digit room code** privately with the other players.
3. Guests select **加入牌桌** (Join table) and enter the address, then the code. Use the D-pad and A to enter digits, L1 to delete, R1 to fill in the virtual LAN prefix and Y to continue. Once everyone is seated, the host selects **开始比赛** (Start tournament). Seats lock at the start.

## Your turn

Each player starts with 60,000 chips. Blinds start at 600/1,200 with a 1,200 big-blind ante and rise every four hands. When raising, use left or right to adjust by 100, up or down by one big blind, or L1 and R1 to switch presets. Going all-in voluntarily takes a second confirmation.

You have **45 seconds** to act. At timeout you check if possible and fold otherwise. Press Y to review the action and see how the main and side pots were split. The clock keeps running in the log and confirmation dialogs. The host deals the next hand, even after busting out.

## Connections and privacy

The game sends unencrypted data over **TCP 39267**. The room code controls entry and provides no encryption. The host’s game handles all hole cards. Play only with people you trust and never forward the port to the public internet.

After a brief connection loss, leave the game open while the client tries to reconnect. The clock keeps running. **The room ends if the host disconnects or quits.** Multiplayer tournaments do not write to solo saves.

## Solo play and classic saves

Choose 自己玩 for the nine-seat final, Vega duel or the 27-person Harbor tournament. Existing 2.1 solo saves are supported. An empty profile can import a compatible unfinished 0.7 tournament without rewriting the original. Legacy special rules, time credits and history remain in the original profile.

Chip sounds use fartheststar’s Poker Chips recordings (CC0). The font is based on Noto Sans SC (SIL OFL 1.1). Solo scenes and fictional characters use artwork generated for the game.
