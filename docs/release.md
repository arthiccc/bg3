bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.16.0/bg3.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/bg3/tree/0.16.0) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash bg3.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** baldur's gate 3 on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it never writes to the game folder.

![astarion's survivor plan next to his damage plan, then karlach, minthara and wyll](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.16.0.gif)

## new in 0.16.0

**everyone has a second build, for not dying.** the floor kills more people than the goblins do. so 10 new plans for hp, movement, staying on ur feet and passing checks. switch w/ the "staying alive" button on a companion's page

- **staying alive table:** hp, movement, chance to slip, crits, and persuasion and deception odds, next to the damage plan. set the DC urself
- **not slipping:** helldusk boots can't be knocked prone at all, and the night walkers ignore grease and ice. danger sense, minthara's aura and ketheric's shield help the rest
- **talking:** astarion is the face now. at rogue 11 his worst roll is a 10, so w/ his gear a DC 20 persuasion or deception check always passes. wyll and minthara are next
- **fewer natural 1s:** advantage takes them from 1 in 20 to 1 in 400. the plans say who gets it and how
- **sharing:** items say who else wants them, cuz there's usually one of each

halfling luck rerolls 1s but no companion is a halfling, so that's only for ur own character. survivor gear is picked by hand from the item rules, the table does the maths

the damage builds got redone in [0.15.0](https://github.com/arthiccc/bg3/releases/tag/0.15.0).

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
