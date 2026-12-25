//! What to carry, how much of it and where to buy more. The names are checked
//! against the game's files by the test at the bottom, and the sellers and their
//! stock come from there. What's worth carrying is a judgement.

pub struct Need {
    pub item: &'static str,
    pub keep: &'static str,
    pub why: &'static str,
    /// runs out, so it belongs on the shopping list
    pub buy: bool,
}

pub struct Group {
    pub name: &'static str,
    pub about: &'static str,
    pub needs: &'static [Need],
}

const fn buy(item: &'static str, keep: &'static str, why: &'static str) -> Need {
    Need { item, keep, why, buy: true }
}

const fn hold(item: &'static str, why: &'static str) -> Need {
    Need { item, keep: "", why, buy: false }
}

// you will finish the game with 94 scrolls and use none. this list knows. it loves you
pub const GROUPS: &[Group] = &[
    Group {
        name: "Always carry",
        about: "The basics. Numbers are for the whole party. Restock when you drop below them.",
        needs: &[
            buy("Potion of Healing", "8", "Throw one at the ground between two hurt people and it heals both. Drinking is only a bonus action"),
            buy("Potion of Greater Healing", "4", "Replaces the small ones once traders have it, from level 5"),
            buy("Potion of Superior Healing", "4", "From level 8"),
            buy("Potion of Supreme Healing", "2", "From level 11. Save them for the last fights"),
            buy("Scroll of Revivify", "3", "Brings someone back on the spot. Give one to two different people, in case the one who has them all goes down"),
            buy("Supply Pack", "3", "40 camp supplies each. A full long rest costs 40, or 80 on Tactician and Honour mode"),
            buy("Thieves' Tools", "6", "One is used up each time a lock beats you"),
            buy("Trap Disarm Toolkit", "4", "You need one to disarm any trap"),
            buy("Shovel", "1", "For the mounds of dirt you only see after a Perception check. It never breaks"),
            buy("Antidote", "2", "Cures poison. Also saves Thulla in the Underdark"),
        ],
    },
    Group {
        name: "Potions and elixirs",
        about: "Potions work right away. Elixirs last until the next long rest, but only one at a time, so drink one every morning.",
        needs: &[
            buy("Elixir of Hill Giant Strength", "1 a day", "Strength 21 for anyone, from the first act. Someone who drinks it daily can leave Strength low"),
            buy("Elixir of Cloud Giant Strength", "1 a day", "Strength 27. Takes over in the last act"),
            buy("Elixir of Bloodlust", "2", "Once a turn, a kill gives another action. Best on whoever finishes things off"),
            buy("Elixir of Vigilance", "2", "+5 to initiative and you can't be surprised. Going first wins the hard fights"),
            buy("Elixir of Battlemage's Power", "2", "Makes a caster's spells much harder to resist"),
            buy("Elixir of Heroism", "2", "Extra hit points and Bless without anyone concentrating"),
            buy("Potion of Speed", "3", "An extra action for three turns. You lose a turn when it ends, so use it to finish a fight"),
            buy("Potion of Invisibility", "2", "To get out, or to steal something in plain sight"),
            buy("Potion of Animal Speaking", "3", "Animals give away secrets and quests all over acts 1 and 3. Lasts until a long rest"),
            buy("Potion of Feather Fall", "2", "Jump down cliffs unhurt, often a shortcut or a way out"),
            buy("Remedial Potion", "2", "Clears several bad conditions at once"),
            buy("Potion of Angelic Reprieve", "2", "Works like a short rest in the middle of a dungeon"),
            buy("Potion of Angelic Slumber", "1", "Works like a long rest where you can't camp. Keep it for the end of the game"),
        ],
    },
    Group {
        name: "Scrolls",
        about: "Anyone can read any scroll. Wizards can also learn the wizard ones for good.",
        needs: &[
            buy("Scroll of Misty Step", "3", "A bonus action to get out of trouble, or up to an archer"),
            buy("Scroll of Dimension Door", "2", "Takes a friend along. The way out for the Iron Throne and other rescues against the clock"),
            buy("Scroll of Globe of Invulnerability", "2", "Nobody inside takes damage. It wins several act 3 fights"),
            buy("Scroll of Fireball", "2", "For groups, before your casters can do it themselves"),
            buy("Scroll of Magic Missile", "2", "Never misses. Finishes off anyone on their last few hit points"),
            buy("Scroll of Haste", "1", "Potion of Speed for longer, but the reader has to concentrate"),
            buy("Scroll of Invisibility", "1", "For scouting or stealing"),
            buy("Scroll of Remove Curse", "1", "Some items and enemies leave curses that only this ends"),
            buy("Scroll of Speak with Dead", "1", "Until someone can do it by themselves. Corpses know passwords and hiding places"),
        ],
    },
    Group {
        name: "Bombs, arrows and coatings",
        about: "Throw or shoot these in the first turn of a hard fight instead of saving them forever.",
        needs: &[
            buy("Smokepowder Bomb", "4", "Big damage from anyone. Several in one pile go off together"),
            buy("Alchemist's Fire", "4", "Cheap, and leaves fire on the ground. Also lights grease and oil"),
            buy("Acid Vial", "2", "Lowers armour class"),
            buy("Holy Water", "2", "For undead and fiends"),
            buy("Void Bulb", "2", "Nobody sells it, so save the ones you find. Pulls everyone nearby into one spot, ready for a fireball or a cliff"),
            buy("Arrow of Many Targets", "5", "Hits several enemies with one shot. The best arrow for most fights"),
            buy("Arrow of Arcane Interference", "2", "Silences a caster"),
            buy("Arrow of Transposition", "2", "Takes the archer to where it lands"),
            buy("Arrow of Roaring Thunder", "2", "Pushes. Off a ledge, it's a kill"),
            buy("Drow Poison", "2", "Can put the target to sleep"),
            buy("Oil of Accuracy", "2", "+2 to hit with that weapon. Good with Great Weapon Master and Sharpshooter"),
            buy("Oil of Combustion", "2", "Targets explode when they take fire damage"),
        ],
    },
    Group {
        name: "Don't sell these",
        about: "They look like junk or quick money and turn out to matter.",
        needs: &[
            hold("Infernal Iron", "Dammon uses it to upgrade Karlach's engine, in acts 1 and 2, and to make gear"),
            hold("Soul Coin", "Karlach burns them for extra fire damage"),
            hold("Mithral Ore", "Makes adamantine gear at the forge in Grymforge"),
            hold("The Necromancy of Thay", "Opens with the dark amethyst from the spiders' cave. Read it, and keep it for act 3, where it can be finished"),
            hold("Noblestalk", "Cures a lost memory. Several people want it, and you only find one in act 1"),
            hold("Auntie Ethel's Hair", "Use it from the bag: +1 to an ability for good"),
            hold("Dawnmaster's Crest", "Takes the Blood of Lathander without setting off the monastery's trap"),
            hold("Owlbear Egg", "Can stand in for the githyanki egg somebody asks you for"),
            hold("Iron Flask", "There's a spectator in it. Throw it into a hard fight, away from your own people"),
            hold("Sussur Tree Bark", "For the blacksmith's masterwork weapon in the Blighted Village"),
        ],
    },
];

/// The acts with traders worth a shopping list.
pub const SHOPS: [&str; 3] = ["Act 1", "Act 2", "Act 3"];

// "I might need it later": the tragedy, in eight pages
pub fn pages() -> usize {
    GROUPS.len() + SHOPS.len()
}

/// (name, note)
pub fn page(n: usize) -> (String, String) {
    match GROUPS.get(n) {
        Some(g) => (g.name.to_string(), format!("{} things", g.needs.len())),
        None => (format!("Restock in {}", SHOPS[(n - GROUPS.len()).min(2)].to_lowercase()), "who sells what".into()),
    }
}

/// Everything that belongs on a shopping list.
pub fn shopping() -> impl Iterator<Item = &'static Need> {
    GROUPS.iter().flat_map(|g| g.needs).filter(|n| n.buy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_items() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let db = crate::db::Db::load(path).unwrap();
        let (p, _) = crate::places::load(path, &db.common, &db.normal).unwrap();
        let mut bad = vec![];
        for n in GROUPS.iter().flat_map(|g| g.needs) {
            let Some(i) = db.normal.items.iter().find(|i| i.name == n.item && !i.spare) else {
                bad.push(n.item);
                continue;
            };
            let mut s: Vec<String> = p.stock(i).iter().map(|x| format!("{} {} {}", x.who, x.act, x.chance.map_or("?".into(), |c| format!("{:.0}%x{:.1}@{}", c * 100.0, x.amount, x.from_level)))).collect();
            let c = s.len();
            s.truncate(7);
            println!("NEED {} [{}] {c}: {} || {}", n.item, i.id, s.join(", "), i.text.replace('\n', " "));
        }
        let of = |n: &str| p.stock(db.normal.items.iter().find(|i| i.name == n && !i.spare).unwrap());
        // always one, however many random scrolls there are besides
        assert!(of("Scroll of Magic Missile").iter().any(|s| s.who == "Quartermaster Talli" && s.chance == Some(1.0) && s.amount == 1.0));
        assert!(of("Elixir of Hill Giant Strength").iter().any(|s| s.who == "Auntie Ethel" && s.act == "Act 1" && s.amount >= 3.0));
        assert_eq!(p.recipe("OBJ_Potion_Healing"), Some("Salts of Rogue's Morsel + any Suspension"));
        assert!(bad.is_empty(), "not in the game: {bad:?}");
    }
}
