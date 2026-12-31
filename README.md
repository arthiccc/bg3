<a href="https://github.com/arthiccc/bg3/releases/latest/download/bg3.exe"><img align="right" src="docs/download.png" width="310" alt="bg3.exe, for windows 10 or 11, 64-bit (x64), 18 MB"></a>
<img src="assets/logo.svg" width="96" alt="">

# bg3

no installer, just the exe. needs bg3 on the same pc. sha256 and what's new are on the [latest release](https://github.com/arthiccc/bg3/releases/latest), and it's built by github actions from the code here.

[![build](https://github.com/arthiccc/bg3/actions/workflows/build.yml/badge.svg)](https://github.com/arthiccc/bg3/actions/workflows/build.yml)

**bg3 items, spells, classes, enemies, quests and maps. offline. one exe.**

ur install already has all the data, so this just reads it. no server, no account, works w/o internet. it never writes to the game folder unless u turn on the dialogue outcomes, and that's one file it can take out again.

same idea as [blitzkit-rust](https://github.com/arthiccc/blitzkit-rust). built w/ Claude.

![home](docs/home.png)

![item page](docs/items.png)

- **items:** real stats, effects and the spells they give. filter by type, rarity + act, sort by damage or AC
- **where to get it:** the act, area and map coordinates, who sells, carries or wears it, which chest it's in, quest rewards, crafting, and the odds for random loot
- **hit chance + damage** for any weapon vs any AC, w/ advantage, crit range and ur own bonuses
- **spells:** damage, saves, range, upcasting, which classes learn it and at what level, which items give it
- **classes:** what all 12 classes and their subclasses get, level by level. feats too
- **enemies:** hp on every difficulty, resistances, immunities, features
- **maps:** the game's own maps and pins, w/ waypoints, quest markers, traders, magic items and people. drag, zoom, point at an item to see what it does, click a pin to see what's there. locations on item and quest pages open the map at that spot
- **quests:** laid out like the game's journal, w/ objectives, a map button and a completed list. every ending w/ its xp and rewards, and which line gets u there. what to aim for in most act 1 quests, w/ the reason. step by step w/ who to talk to, where, and what to answer. names of people, places, items and creatures in the text are links: places open the map right there endings stay hidden till u click
- **conversations:** read them in order, w/ who says what, every answer, what it changes, who likes it and by how much, and what happens if u pass or fail the roll
- **people:** everyone who talks, w/ their portrait, title, race, where they are and which quests they're in. how they're related (father, old friend, patron..) comes w/ the line from the game that says so. point at any name to see who it is. lines from later acts stay hidden
- **voice lines:** play any recorded line next to its text, or a whole part in a row. english only, straight from ur install
- **easy to miss:** things on a timer, and the bonus xp stuff the journal never tells u about
- **essentials:** what to always carry and how many, what not to sell, and a shopping list per act w/ which trader has it. tick stuff off as u get it. point at an item to see what it does
- **builds:** a level 1 to 12 plan for all 10 companions, laid out like leveling up in the game. go level by level, see what to pick and what u get, and click anything to read what it does. the app works out the damage itself from ur game files: best weapons u can get by each act, damage per turn vs any AC, and every split over up to three of the 12 classes compared. everyone also has a balanced plan that fixes what's wrong w/ the damage one, and a plan for staying alive: more hp, more movement, not slipping on ice and grease, and passing dialogue checks, w/ all three next to each other. astarion and lae'zel also have a comfort plan: fewer misses, failed saves and broken picks, damage last
- **over the game:** a small window that stays on top while u play, w/ what to do, wear and pick next. it sees who's selected from the portrait on screen, and switches between astarion and lae'zel by itself. everyone else u pick by hand
- **arrows on the buttons:** on astarion's and lae'zel's turn, numbered arrows on the hotbar show what to press next. skips what's used up, puts heals first when someone's badly hurt
- **spells:** what to cast when, for those two. if a concentration spell is up, the buttons that would end it get a red cross
- **outcomes in dialogue:** adds what an answer does behind the answer, in the game: who likes it and by how much, the DC, pass and fail, fights, broken oaths, romances. off till u turn it on. in co-op only u see it
- **honour mode** switch, and what it changes on each page
- **compare** up to 6 weapons or armour pieces side by side
- **home:** pick the act ur in and jump to its quests, map, easy to miss stuff and shopping list. pin pages to keep them there
- **search** (ctrl+f) finds anything: items, spells, quests, people, maps, traders, and every line anyone says. typos, missing commas and wrong word order are ok. click a line and the conversation opens right there
- up/down goes through a list, alt+left goes back, ctrl and + or - changes the text size. it remembers ur ticks, pins and settings

![creature page](docs/creature.png)

![where an item is](docs/where.png)

![map](docs/map.png)

![quest page](docs/quest-page.png)

![essentials](docs/essentials.png)

![companion build](docs/build.png)

## not in it yet

- some items have no source in the files. those are given in a conversation or never used, and the page says so
- recommended endings for act 2 and 3. those quests show everything else already
- some quest endings don't show what sets them off, cuz the scripts do it in a way the app can't follow. a choice can also list things that only happen if u did something earlier
- the "don't miss it" warnings are checked against the game's scripts. the 10 that aren't in there come from [bg3.wiki](https://bg3.wiki/wiki/Time-sensitive_activities) and say so
- some creatures only have an internal name
- the build maths counts dice, bonuses, class rules and item effects that change attacks. it doesn't count spells, elixirs or party buffs. what's in and out is listed on the page
- an enemy's final AC. it shows the value in the files, before dex and gear
- the arrows are a fixed order. they don't know where enemies are, and don't show in screenshots
- the window over the game only knows astarion's and lae'zel's portraits, w/ their usual looks. it needs the game in borderless or windowed
- languages other than english

## run it

**1.** [download bg3.exe](https://github.com/arthiccc/bg3/releases/latest/download/bg3.exe) and put it anywhere

**2.** open it. windows may say it "protected your pc" cuz the exe isn't signed: click **more info**, then **run anyway**

**3.** pick the act ur in

what changed in each version is on the [releases page](https://github.com/arthiccc/bg3/releases). want the newest build before it's released? sign in to github, open the latest green run in [actions](https://github.com/arthiccc/bg3/actions/workflows/build.yml), and grab `bg3-windows` at the bottom.

if it doesn't find the game by itself, paste the folder's path or drop the folder on the window. it's the one w/ `Data` and `bin` inside.

to test against a real install: `BG3_PATH="D:\...\Baldurs Gate 3" cargo test`

the map images are read w/ a reader based on [lslib](https://github.com/Norbyte/lslib) (MIT)'s notes on the format.

voice lines are decoded w/ [ww2ogg-rs](https://github.com/coconutbird/ww2ogg-rs) (BSD) and [lewton](https://github.com/RustAudio/lewton) (MIT).

## license

AGPL-3.0. not affiliated w/ Larian Studios or Wizards of the Coast. the game's data, text and icons are theirs, and are read from ur own copy.
