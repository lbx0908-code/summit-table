# Credits

The generated sapphire, ruby and crown table textures accompany the final 18, final nine and heads-up respectively. The game captures the milestone screenshots during seeded tournaments.

The chips, flags, mountain emblem, card faces and layout are drawn by the game. The generated `assets/championship-table.png` depicts a stitched leather rail, walnut veneer, brass trim and pearl inlays. All Store screenshots use the gameplay renderer. `assets/portraits.png` is a generated studio portrait atlas of fictional adult contestants. The 27 portraits and country identifiers follow players through seat changes. Four chip sounds use fartheststar's CC0 field recordings. See `assets/chips/CREDITS.txt`. The remaining sound cues are synthesized.

The bundled SummitScoreboard face is a renamed static subset of Noto Sans SC from the Google Fonts `ofl/notosanssc` directory, under SIL Open Font License 1.1. The original notice is in `assets/OFL.txt`. Run `scripts/font.py` with the upstream variable TTF to regenerate it with fontTools.

Rendering uses tiny-skia, fontdue and raylib. Input uses Gizlet device-input. Cargo.lock lists their versions. The packager includes the dependency license files present in their source distributions.

## LAN and new solo scenes

The original project's generated harbor, portrait, thinking pose and three table scenes are embedded in the new solo game. They portray fictional adults. The LAN menu, felt table, seat panels and in-game cards use the native renderer. Screenshots were produced by the game on the loopback test table. The optional Georgia Bold font is loaded only when already installed on the user's Mac and is not included in the package.
