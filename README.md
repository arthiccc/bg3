# bg3

[![build](https://github.com/arthiccc/bg3/actions/workflows/build.yml/badge.svg)](https://github.com/arthiccc/bg3/actions/workflows/build.yml)

**bg3 items, spells, classes and enemies. offline. one exe.**

ur install already has all the data, so this just reads it. no server, no account, works w/o internet. it never writes to the game folder.

same idea as [blitzkit-rust](https://github.com/arthiccc/blitzkit-rust). built w/ Claude.

![item page](docs/items.png)

- **items:** real stats, effects and the spells they give. filter by type + rarity, sort by damage or AC
- **hit chance + damage** for any weapon vs any AC, w/ advantage, crit range and ur own bonuses
- **spells:** damage, saves, range, upcasting, which classes learn it and at what level, which items give it
- **classes:** what all 12 classes and their subclasses get, level by level. feats too
- **enemies:** hp on every difficulty, resistances, immunities, features
- **honour mode** switch, and what it changes on each page
- **compare** up to 6 weapons or armour pieces side by side
- search looks in effects too, typos are ok

![creature page](docs/creature.png)

## not in it yet

- where items are found
- names of some bosses. they're set in the level files, so those show up under their internal name
- an enemy's final AC. it shows the value in the files, before dex and gear
- languages other than english

## run it

open the exe. if it doesn't find the game by itself, paste the folder's path at the top right or drop the folder on the window. it's the one w/ `Data` and `bin` inside.

to test against a real install: `BG3_PATH="D:\...\Baldurs Gate 3" cargo test`

## license

AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast. the game's data, text and icons are theirs, and are read from ur own copy.
