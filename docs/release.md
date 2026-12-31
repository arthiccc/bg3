bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.21.0/bg3.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/bg3/tree/0.21.0) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash bg3.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** baldur's gate 3 on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it only writes to the game folder if u turn on dialogue outcomes, see below.

![red crosses on the buttons that would end spirit guardians, then the spells tab with what to cast when](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.21.0.gif)

## new in 0.21.0

**spells tab** in the window over the game, for astarion and lae'zel

- what to cast and when: after a long rest, friend down, one big enemy
- what the arrows want right now is highlighted

**warning before u end ur own spell**

- only one concentration spell can be up at a time. when one is, the buttons that would end it get a red cross on ur turn, and the window says which spell is up
- needs **arrows on the buttons to press** on, in **settings**
- it reads the small icon under the portrait, so it only knows their usual spells, not ones from items or scrolls

fixed: the arrows no longer point at Spirit Guardians while another concentration spell is up

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
