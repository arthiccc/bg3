bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.14.0/bg3.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/bg3/tree/0.14.0) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash bg3.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** baldur's gate 3 on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it never writes to the game folder.

![searching for boots, seeing who has the key, then a puzzle's answer and a quest line that lights up](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.14.0.gif)

## new in 0.14.0

**locks and keys.** items in a locked chest now say how hard it is to pick, which key opens it, and who has that key. helldusk boots? gortash has it. the bank vault keys are in there too

**puzzles.** new part of the Quests tab w/ 16 puzzles and their answers, each w/ a spot on the map. items behind one link to it. the moon discs and the chess boards are solved from the game's own rules

**fixed:**
- **search:** opening a quest from ctrl+f now lights up what u searched for, like conversations did. if it's in an ending it only tells u it's in there
- **maps:** house of hope was missing. so was the zhentarim hideout's lower floor
- **maps:** cazador's dungeon and the sorcerous vault have their real names now
- **maps:** search finds smaller places on a map too, like the guildhall

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
