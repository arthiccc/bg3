bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.19.0/bg3.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/bg3/tree/0.19.0) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash bg3.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** baldur's gate 3 on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it only writes to the game folder if u turn on dialogue outcomes, see below.

![the window over the game, switching from astarion to lae'zel when the portrait changes](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.19.0.gif)

## new in 0.19.0

two things for while ur playing. both are in **settings**, both are off till u turn them on, and both only touch ur own pc, so co-op friends need nothing and see nothing

**ur build, over the game**

- a small window that stays on top: what to do in a fight, what to wear, what to pick next level
- select astarion or lae'zel in the game and it switches by itself. it looks at the portrait at the bottom of the screen, it doesn't read or change the game's memory
- everyone else u pick by clicking the name. drag it anywhere, fold it to one line
- the game has to be in borderless or windowed

**outcomes behind dialogue answers**

`Confess the truth to her. [DC 10 | pass: +10 Shadowheart | fail: -5 Shadowheart]`

- over 8,000 answers: who likes it and by how much, the DC, what pass and fail do, fights, broken oaths, romances
- made from ur own game files, so it fits the version u have. after a game update the app tells u to make it again
- it's one file in `Data\Localization\English`, and **remove** deletes it. nothing of the game's own is changed. english only
- close the game before adding or removing it
- no note doesn't mean nothing happens. some outcomes are in scripts the app can't follow

**comfort plans** for astarion and lae'zel. fewer misses, fewer failed saves and locks, more hp, damage last

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
