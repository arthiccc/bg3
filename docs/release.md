## [⬇ download bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.12.0/bg3.exe)

bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** windows + baldur's gate 3 on the same pc. it never writes to the game folder.

![clicking a name in a quest opens the map, and people show how they're related](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.12.0.gif)

## new in 0.12.0

**[ quests ]**
- names in the text are links now: places open the map right there, people, items and creatures show a card
- each step shows its map spots
- "happens when" notes read like normal sentences

**[ people ]**
- how they're related: father, old friend, patron.. 57 of them, each from a line in the game
- lines from later acts stay hidden better

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
