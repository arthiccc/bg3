bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.17.0/bg3.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/bg3/tree/0.17.0) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash bg3.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** baldur's gate 3 on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it never writes to the game folder.

![lae'zel's three plans, then the balanced astarion, wyll and gale](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.17.0.gif)

## new in 0.17.0

**a third build for everyone: balanced.** the damage plans have holes. this one starts from what's wrong w/ each character's damage plan and fixes that, and keeps most of the damage

- **what's wrong, and the fix:** the list is on top of every balanced page. bad saves from the risky ring, 9 m of movement, only two feats, nobody to pick locks before level 6, and so on
- **what it costs:** between 14% and 35% of the damage over three turns. astarion loses the least, minsc the most
- **what it gives:** more movement for everyone, and more hp for everyone but wyll. he keeps the same hp and gets better at talking
- **all three next to each other:** damage, hp, movement, slipping, crits and dialogue odds in one table

shadowheart, gale, halsin and jaheira have no damage number, cuz the calculator only does attacks

the staying alive builds came in [0.16.0](https://github.com/arthiccc/bg3/releases/tag/0.16.0).

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
