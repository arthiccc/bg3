bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.13.2/bg3.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/bg3/tree/0.13.2) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash bg3.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** baldur's gate 3 on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it never writes to the game folder.

![a warning on a quest, and one that's marked as wiki only](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.13.2.gif)

## new in 0.13.2

**every "don't miss it" warning got checked against the game's own scripts.** 32 of 42 are in there. the other 10 come from [bg3.wiki](https://bg3.wiki) only, and the app says so next to them

corrected:
- **rugan and olly:** they're lost if the whole party leaves the risen road. going to camp counts
- **waukeen's rest:** walking away from the inn is enough, not just resting or fast travel
- **mirkon:** leaving the grove kills him too
- **karlach:** she only leaves if u promised to deal w/ the paladins and didn't
- **thulla:** the boat to grymforge counts as one of her three rests
- **florrick in act 2:** she leaves once u've been in moonrise, not after a long rest
- **halsin's portal:** go by the timer on screen, and don't run from the fight
- **dolly thrice:** kar'niss is the danger, not act 3
- **devella:** removed. she just moves to the basilisk gate

the act 2 and 3 warnings came in [0.13.1](https://github.com/arthiccc/bg3/releases/tag/0.13.1).

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
