bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.20.0/bg3.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/bg3/tree/0.20.0) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash bg3.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** baldur's gate 3 on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it only writes to the game folder if u turn on dialogue outcomes, see below.

![numbered arrows on the hotbar: astarion's sneak attack, shoot and hide, then lae'zel's heal in red because a friend is badly hurt](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.20.0.gif)

## new in 0.20.0

**arrows on the buttons to press**, for astarion and lae'zel. turn it on in **settings**

- numbered arrows on ur hotbar, in the order of the comfort plan. only on their turn
- it finds the buttons itself, so ur hotbar can be in any order
- used up buttons are skipped. nothing left? the arrow goes to End Turn
- red arrows when they or someone in the party lost half their hp: heals and ways out come first
- clicks go through. it only looks at the screen, so co-op friends need nothing and see nothing
- it doesn't know where enemies stand or what ur fighting. it's an order, not a brain
- the arrows don't show in screenshots or recordings, or the app would be reading its own arrows. the gif is drawn from real screenshots

**less text**

- the window over the game is now one short line. **Open** brings the rest back

from 0.19.0, also in settings: ur build over the game, and what each dialogue answer does

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
