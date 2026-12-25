## [⬇ download bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.12.1/bg3.exe)

bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** windows + baldur's gate 3 on the same pc. it never writes to the game folder.

![the corrected idol advice, and rolan's family](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.12.1.gif)

## new in 0.12.1

checked the riskiest quest tips, all the act 1 timers and some of the relationships against [bg3.wiki](https://bg3.wiki). where it disagreed, i looked in the game files too. fixed:

**[ quests ]**
- sacred idol: take it after the ritual stops. during it, the druids attack the tieflings
- baelen: his bag has scrolls of misty step. the noblestalk grows in the field
- auntie ethel: she only offers the deal under 20% health, on her own turn. sparing her breaks some paladin oaths
- zaith'isk: failed checks can be undone w/ a mind flayer parasite
- nere's timer and the githyanki patrol are more exact

**[ people ]**
- rolan, cal and lia are family now
- orin and sarevok: the full story
- some act 2 and 3 quotes showed up in act 1. hidden now

**[ builds ]**
- halsin: tavern brawler only counts for the earth myrmidon

names in quests being clickable and the 57 relationships came in [0.12.0](https://github.com/arthiccc/bg3/releases/tag/0.12.0).

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
