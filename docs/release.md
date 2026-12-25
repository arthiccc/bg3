## [⬇ download bg3.exe](https://github.com/arthiccc/bg3/releases/download/0.13.0/bg3.exe)

bg3 items, spells, enemies, quests, people, maps and builds. offline. reads ur own game files. free, open source, no account.

**1.** download the exe, put it anywhere
**2.** open it. it looks for ur bg3 folder by itself. if it can't find it, paste the folder's path (the one w/ `Data` and `bin` inside)
**3.** pick the act ur in

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** windows + baldur's gate 3 on the same pc. it never writes to the game folder.

![a quest, a build and a shopping list, each on one page](https://raw.githubusercontent.com/arthiccc/bg3/main/docs/0.13.0.gif)

## new in 0.13.0

**way less scrolling.** pages used to be one narrow strip w/ nothing next to it. now they fill the window in up to 4 columns, read down then across. bigger window = less scrolling

- **quests:** journal, best outcome, endings, conversations and people are on one page. best outcome and endings stay shut till u click, so no spoilers by accident
- **builds:** levels, gear, how to play and damage all at once when the window is wide enough. smaller windows keep the tabs
- **essentials:** the shopping lists put what a trader is likely to have first, the rest is folded away
- **people cards** wrap instead of getting cut off

the quest tips got checked against [bg3.wiki](https://bg3.wiki) in [0.12.1](https://github.com/arthiccc/bg3/releases/tag/0.12.1).

## good to know

- recommended endings are act 1 only for now
- there are spoilers in here. quest endings stay hidden till u click, and lines from later acts stay hidden till u set ur act on Home

**something broken?** [open an issue](https://github.com/arthiccc/bg3/issues/new) w/ a screenshot.

built w/ Claude. AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast.
