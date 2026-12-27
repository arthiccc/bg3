bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.18.0/bg3.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/bg3/tree/0.18.0) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash bg3.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** baldur's gate 3 on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it never writes to the game folder.

![lae'zel's cleric level, then astarion as a swords bard and the splits table](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.18.0.gif)

## new in 0.18.0

**damage builds redone, w/ all 12 classes.** the calculator only knew 7 classes, and i made it keep some of them. now it tries every split over up to three classes, 12,838 of them, and nothing is forced

| over 3 turns, AC 15 | before | now | later in the day |
|---|---|---|---|
| lae'zel: fighter 11 / cleric 1 | 471 | **553** | 448 |
| astarion: bard 8 / fighter 3 / cleric 1 | 355 | **521** | 437 |
| astarion, crossbows: bard 6 / rogue 4 / fighter 2 | 391 | **500** | 500 |
| minthara: paladin 6 / cleric 4 / fighter 2 | 387 | **537** | 275 |
| minsc: bard 8 / rogue 3 / cleric 1 | 356 | **512** | 431 |
| wyll: warlock 2 / sorcerer 8 / fighter 2 | 339 | **339** | 226 |
| karlach: same as before | 436 | **436** | 436 |

- **why cleric:** one war domain level is a bonus action attack, 3 times per long rest
- **why bard:** swords bard's slashing flourish shoots two arrows for one attack, and both can hit the same guy. it comes back on a short rest
- **later in the day:** new column for when everything that needs a long rest is gone, cuz some builds only look good in the first fight
- **balanced plans** for lae'zel, astarion, minthara and minsc are redone too. they do 64% to 77% of the new damage, w/ more movement and hp

a plan is within 5% of the best split, either rested or over a day. minsc isn't a ranger in his damage plan anymore, his balanced one still is. not counted yet: hexblade, arcane archer and monks punching

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
