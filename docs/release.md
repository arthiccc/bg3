bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.15.0/bg3.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/bg3/tree/0.15.0) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash bg3.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** baldur's gate 3 on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it never writes to the game folder.

![astarion's two builds, w/ a reason under every item and what each one adds](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.15.0.gif)

## new in 0.15.0

**builds got their gear redone.** the old lists were picked by hand. now the damage gear is checked against every magic item in the game, and each item says why it's there

- **item effects count now:** advantage, extra damage, wider crits, +to hit. so the dead shot beats gontr mael, and titanstring bow w/ the strength club is the best bow till act 3
- **better picks:** balduran's giantslayer, horns of the berserker, dark justiciar gauntlets, gauntlets of frost giant strength, luminous gloves and more
- **gear that adds damage:** a new list on every damage build. someone else already wearing it? take the next one
- **second astarion build:** thief w/ a hand crossbow in each hand. about 10% more than the archer over three turns, unless u can ambush
- **class splits:** if a split does more by giving up the character's own class, the page says so. for astarion that's fighter 11 / rogue 1, about 10% more

caster gear (shadowheart, gale, halsin, jaheira) is still picked by hand from the item texts. the calculator only does attacks

locks, keys and puzzles came in [0.14.0](https://github.com/arthiccc/bg3/releases/tag/0.14.0).

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
