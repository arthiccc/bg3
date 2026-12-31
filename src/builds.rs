//! Three plans for each companion: damage, staying alive, and one in between.
//! Astarion has a second archer, and he and Lae'zel have one for comfort. The class splits
//! and the damage gear come out of `minmax`, the rest is checked against the
//! game's files by the tests at the bottom.

use crate::db::{Db, Item};
use crate::minmax::{self, CLASSES, Fx, Split, Style, effects, slot};
use crate::places::Places;

pub struct Build {
    pub who: &'static str,
    pub title: &'static str,
    pub pitch: &'static str,
    /// STR DEX CON INT WIS CHA at level 1, a point buy with its +2 and +1
    pub scores: [i32; 6],
    /// (class, subclass, levels), taken in this order
    pub steps: &'static [(&'static str, &'static str, u32)],
    /// (character level, feat, how to spend it)
    pub feats: &'static [(u32, &'static str, &'static str)],
    /// (character level, spells or features to choose)
    pub picks: &'static [(u32, &'static [&'static str])],
    /// (act, (item, why))
    pub gear: &'static [(u32, &'static [(&'static str, &'static str)])],
    pub style: Option<Style>,
    /// classes the splits are compared over, and what has to stay
    pub play: &'static [&'static str],
}

/// Everyone's plans, the first one is the usual one.
pub fn plans(who: &str) -> impl Iterator<Item = (usize, &'static Build)> {
    let me = who.split(',').next().unwrap_or(who).to_string();
    BUILDS.iter().enumerate().filter(move |(_, b)| b.who.split(',').next() == Some(&*me))
}

/// An item of a plan. Some names are used twice, then it's the one that does
/// something: there's an Emerald Ring that's only a ring.
pub fn item<'a>(db: &'a Db, name: &str) -> Option<&'a Item> {
    let all = || db.normal.items.iter().filter(|i| i.name == name && !i.spare);
    all().find(|i| !i.boosts.is_empty() || !i.passives.is_empty()).or_else(|| all().next())
}

impl Build {
    /// Made to stay alive, not to do damage.
    pub fn survivor(&self) -> bool {
        self.who.ends_with(", survivor")
    }
    /// Damage with its holes filled.
    pub fn balanced(&self) -> bool {
        self.who.ends_with(", balanced")
    }
    /// Survival and luck over damage: fewer misses, failed saves and broken picks.
    pub fn comfort(&self) -> bool {
        self.who.ends_with(", comfort")
    }
    /// The score for `minmax::damage`, which takes every feat after the first for
    /// two points of the main ability. Some of a balanced plan's aren't.
    pub fn score_at(&self, level: u32) -> i32 {
        let main = match self.style {
            Some(Style::Bow | Style::Pair) => "Dexterity",
            Some(Style::Blast) => "Charisma",
            _ => "Strength",
        };
        let own = |f: &str| matches!(f, "Great Weapon Master" | "Sharpshooter" | "Tavern Brawler");
        let other = self.feats.iter().filter(|f| self.balanced() && f.0 <= level && !own(f.1) && !f.2.starts_with(main)).count();
        self.score() - 2 * other as i32
    }
    /// Damage with the act 3 gear.
    pub fn fight(&self, db: &Db, p: &Places, ac: i32) -> Option<minmax::Damage> {
        let (style, s) = (self.style?, self.split(12));
        let fx = self.bonus(db, 3);
        let arm = if style == Style::Blast { None } else { minmax::weapons(db, p, &s, style, self.who, self.score_at(12), ac, 3, &fx).first().map(|x| x.0) };
        let fx = arm.map_or(fx, |i| fx + effects(db, i, style, self.who));
        minmax::damage(&s, style, arm, self.score_at(12), ac, &fx)
    }
    /// Class levels once the character is `level`.
    pub fn split(&self, level: u32) -> Split {
        let (mut s, mut left) = ([0; 12], level);
        for (class, _, n) in self.steps {
            let take = left.min(*n);
            left -= take;
            if let Some(i) = CLASSES.iter().position(|c| c == class) {
                s[i] += take;
            }
        }
        s
    }
    /// (class, subclass, level in it) gained at a character level.
    pub fn step(&self, level: u32) -> Option<(&'static str, &'static str, u32)> {
        let mut before = 0;
        for (i, (class, sub, n)) in self.steps.iter().enumerate() {
            if level <= before + n {
                let had: u32 = self.steps[..i].iter().filter(|s| s.0 == *class).map(|s| s.2).sum();
                return Some((class, sub, had + level - before));
            }
            before += n;
        }
        None
    }
    /// What's worn by the end of an act. A later piece takes the place of the
    /// oldest one in the same spot.
    pub fn wear<'a>(&self, db: &'a Db, act: u32) -> Vec<&'a Item> {
        let mut on: Vec<&Item> = vec![];
        let names = self.gear.iter().filter(|g| g.0 <= act).flat_map(|g| g.1);
        for i in names.filter_map(|(n, _)| item(db, n)) {
            let Some((spot, most)) = slot(i) else { continue };
            let same: Vec<usize> = (0..on.len()).filter(|k| slot(on[*k]).is_some_and(|x| x.0 == spot)).collect();
            if same.len() >= most {
                on.remove(same[0]);
            }
            on.push(i);
        }
        on
    }
    /// What all of that adds to an attack.
    pub fn bonus(&self, db: &Db, act: u32) -> Fx {
        self.style.map_or(Fx::default(), |s| self.wear(db, act).into_iter().map(|i| effects(db, i, s, self.who)).fold(Fx::default(), |a, b| a + b))
    }
    /// The score attacks use.
    pub fn score(&self) -> i32 {
        match self.style {
            Some(Style::Bow | Style::Pair) => self.scores[1],
            Some(Style::Blast) => self.scores[5],
            _ => self.scores[0],
        }
    }
}

// Withers takes 100 gold per respec and has never once asked if you're okay
pub const BUILDS: &[Build] = &[
    Build {
        who: "Lae'zel",
        title: "Battle Master with a priest's blessing",
        pitch: "Three heavy swings an action, six with Action Surge, all at +10 damage. One War cleric level adds a fourth swing as a bonus action, three times a day.",
        scores: [17, 14, 16, 8, 10, 8],
        steps: &[("Fighter", "Battle Master", 5), ("Cleric", "War Domain", 1), ("Fighter", "Battle Master", 6)],
        feats: &[(4, "Great Weapon Master", "Turn its -5 to hit, +10 damage on"), (7, "Ability Improvement", "Strength +2"), (9, "Ability Improvement", "Strength +1, Wisdom +1")],
        picks: &[(1, &["Great Weapon Fighting"]), (3, &["Precision Attack", "Trip Attack", "Riposte"]), (6, &["Guidance", "Bless", "Healing Word"]), (8, &["Menacing Attack", "Pushing Attack"])],
        gear: &[
            (1, &[
                ("Silver Sword of the Astral Plane", "+3, and 1d6 psychic more because she's githyanki. Nothing in act 1 or 2 beats it"),
                ("Gloves of the Growling Underdog", "advantage with two enemies around her"),
                ("Caustic Band", "+2 acid on every hit"),
                ("Adamantine Scale Mail", "no crits on her, and attackers are left reeling. Made at the Adamantine Forge"),
                ("Haste Helm", "movement to reach the first target"),
                ("Amulet of Misty Step", "gets her to an archer or up a ledge"),
            ]),
            (2, &[
                ("Risky Ring", "advantage on every attack. Saves get worse, so take it off when enemies cast"),
                ("Dark Justiciar Gauntlets", "+1d4 necrotic on every hit. The Risky Ring already gives the advantage the old gloves did"),
                ("Cloak of Protection", "+1 AC and saves"),
                ("Evasive Shoes", "+1 AC"),
            ]),
            (3, &[
                ("Balduran's Giantslayer", "+3, and her Strength counts twice. Ansur has it"),
                ("Legacy of the Masters", "+2 to hit and +2 damage, the most of any gloves"),
                ("Horns of the Berserker", "+2 to hit anyone already hurt, +2 damage while she isn't at full health"),
                ("Armour of Agility", "AC 19 with her Dexterity, and +2 on every save"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Cloak of Displacement", "enemies have disadvantage until they hit her once"),
                ("Helldusk Boots", "turns a failed save into a success, once a turn as a reaction"),
            ]),
        ],
        style: Some(Style::TwoHanded),
        play: &[
            "The Silver Sword is on Voss at the Mountain Pass. Don't fight him for it: make him drop it with Command or a disarm, grab it and leave",
            "War Priest has no button. Attack, and the next attack costs the bonus action and a charge",
            "The three charges come back with a long rest. To save them for a bigger fight, end her turn before the bonus action goes",
            "Precision Attack only when an all-in swing would just miss",
            "Trip first: everyone in melee then attacks with advantage",
            "Action Surge on turn one, on the most dangerous target",
            "If you never long rest, Fighter 11 / Barbarian 1 is a little better in the fights after the first",
        ],
    },

    Build {
        who: "Lae'zel, balanced",
        title: "Three swings and a bit of everything",
        pitch: "The same classes as the damage plan, with the HP, movement and saves it gives away.",
        scores: [17, 14, 16, 8, 10, 8],
        steps: &[("Fighter", "Battle Master", 5), ("Cleric", "War Domain", 1), ("Fighter", "Battle Master", 6)],
        feats: &[(4, "Great Weapon Master", "Turn its -5 to hit, +10 damage on"), (7, "Ability Improvement", "Strength +2"), (9, "Tough", "24 more HP")],
        picks: &[(1, &["Great Weapon Fighting"]), (3, &["Precision Attack", "Trip Attack", "Riposte"]), (6, &["Guidance", "Bless", "Shield of Faith"]), (8, &["Menacing Attack", "Evasive Footwork"])],
        gear: &[
            (1, &[
                ("Silver Sword of the Astral Plane", "+3, and 1d6 psychic more because she's githyanki"),
                ("Gloves of the Growling Underdog", "advantage with two enemies around her"),
                ("Caustic Band", "+2 acid on every hit"),
                ("Emerald Ring", "+3 m movement, where the damage plan has a Risky Ring"),
                ("Adamantine Scale Mail", "no crits on her, and attackers are left reeling"),
                ("Haste Helm", "movement in the first turns"),
                ("Amulet of Misty Step", "gets anywhere in sight for a bonus action"),
            ]),
            (2, &[
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Balduran's Giantslayer", "+3, and her Strength counts twice"),
                ("Gauntlets of Frost Giant Strength", "Strength 23, and the sword counts it twice"),
                ("Armour of Agility", "all of Dexterity counts for AC, and +2 on every save"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Helldusk Boots", "can't be knocked prone, rough ground doesn't slow, and a failed save can be turned around"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
            ]),
        ],
        style: Some(Style::TwoHanded),
        play: &[
            "Precision Attack when an all-in swing would just miss. That covers for the advantage she gave up",
            "Trip first, then swing with advantage",
            "Shield of Faith is +2 AC, and she has nothing else to concentrate on",
            "Action Surge can wait for the turn that matters, this plan isn't built around turn one",
        ],
    },

    Build {
        who: "Lae'zel, survivor",
        title: "Fighter who won't fall over",
        pitch: "Rerolls failed saves, halves weapon hits in a rage, and gets across the field without touching the bad floor.",
        scores: [17, 14, 16, 8, 10, 8],
        steps: &[("Fighter", "Battle Master", 5), ("Barbarian", "", 2), ("Fighter", "Battle Master", 5)],
        feats: &[(4, "Tough", "24 more HP by level 12"), (8, "Mobile", "+3 m movement, and leaving melee is free after an attack"), (10, "Lucky", "Three rerolls a day. Save them for saves and natural 1s")],
        picks: &[(1, &["Defence"]), (3, &["Precision Attack", "Rally", "Evasive Footwork"])],
        gear: &[
            (1, &[
                ("Silver Sword of the Astral Plane", "still the best sword until act 3"),
                ("Adamantine Scale Mail", "no crits on her, and attackers are left reeling"),
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Hoarfrost Boots", "can't slip on ice. Grease still needs a save"),
                ("Haste Helm", "more movement for the first three turns"),
                ("Amulet of Misty Step", "out of a surface, or off a ledge, without touching it"),
            ]),
            (2, &[
                ("Ring of Free Action", "grease, mud and webs don't slow, and no paralysis"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Balduran's Giantslayer", "+3, and her Strength counts twice"),
                ("Gauntlets of Frost Giant Strength", "Strength 23, which also helps against shoves"),
                ("Armour of Agility", "all of Dexterity counts for AC, and +2 on every save"),
                ("Boots of Persistence", "+3 m movement, nothing slows it, no paralysis, +1 Dexterity saves"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Amulet of Greater Health", "Constitution 23: the most HP one item gives, and advantage on those saves"),
            ]),
        ],
        style: None,
        play: &[
            "Danger Sense gives advantage on Dexterity saves against surfaces, traps and spells. That's what keeps her up on ice and grease",
            "Reckless Attack gives advantage, so a natural 1 goes from 1 in 20 to 1 in 400. Enemies get advantage back, so rage first",
            "Indomitable rerolls one failed save a day",
            "Githyanki can jump far and cast Misty Step. Go over a surface instead of through it",
        ],
    },
    Build {
        who: "Astarion",
        title: "Swords Bard with a longbow",
        pitch: "Slashing Flourish shoots two arrows for one attack, and both can go into the same enemy. The inspiration for it comes back on a short rest.",
        scores: [8, 17, 14, 8, 10, 16],
        steps: &[("Bard", "College of Swords", 6), ("Cleric", "War Domain", 1), ("Fighter", "Battle Master", 2), ("Bard", "College of Swords", 2), ("Fighter", "Battle Master", 1)],
        feats: &[(4, "Sharpshooter", "Turn its -5 to hit, +10 damage on"), (11, "Ability Improvement", "Dexterity +2")],
        picks: &[(1, &["Healing Word", "Longstrider", "Faerie Fire", "Dissonant Whispers"]), (3, &["Slashing Flourish (Ranged)", "Invisibility"]), (5, &["Hypnotic Pattern"]), (7, &["Guidance", "Bless"]), (8, &["Archery"]), (12, &["Precision Attack", "Trip Attack", "Menacing Attack"])],
        gear: &[
            (1, &[
                ("Titanstring Bow", "adds Strength to damage. The best bow until act 3, with the club below"),
                ("Club of Hill Giant Strength", "makes Strength 19, so the bow above does +4. Just hold it"),
                ("Gloves of Archery", "+2 damage a shot, from the start of the act"),
                ("Gloves of Dexterity", "Dexterity 18 and +1 to hit. Better than Gloves of Archery once you reach the crèche"),
                ("Caustic Band", "+2 acid on every hit"),
                ("Haste Helm", "movement to get to high ground"),
            ]),
            (2, &[
                ("Risky Ring", "advantage on every attack. Saves get worse, so take it off when enemies cast. Pays back Sharpshooter's -5"),
                ("Dark Justiciar Gauntlets", "+1d4 necrotic on every hit"),
                ("Marksmanship Hat", "+1 to hit with bows"),
                ("Yuan-ti Scale Mail", "all of his Dexterity counts, and it doesn't hurt Stealth"),
            ]),
            (3, &[
                ("The Dead Shot", "proficiency counts twice to hit, and it crits on 19. More damage than Gontr Mael"),
                ("Helldusk Gloves", "+1d6 fire on every hit"),
                ("Sarevok's Horned Helmet", "crits on one number lower again, so 18 with the bow above"),
                ("Armour of Agility", "AC 22 with his Dexterity, and +2 on every save"),
                ("Shade-Slayer Cloak", "one number lower again on the shot from hiding"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Helldusk Boots", "turns a failed save into a success, once a turn as a reaction"),
            ]),
        ],
        style: Some(Style::Bow),
        play: &[
            "Slashing Flourish is an attack, so Extra Attack and Action Surge work with it. Click the same enemy twice",
            "Spend all the inspiration on turn one, then short rest. From Bard 5 it all comes back",
            "At Bard 3 take expertise in Persuasion and Sleight of Hand: he talks and opens locks now",
            "Level 5 is weak, with one attack a turn. Play him as a Fighter until level 6, then let Withers turn him into this",
            "War Priest adds a bonus action shot, three times a day. It goes off by itself on the next attack",
            "High ground gives +2 to hit, which pays back part of Sharpshooter's -5",
            "Titanstring Bow adds your Strength modifier, so it's far better with Club of Hill Giant Strength in the melee slot or a strength elixir",
        ],
    },

    Build {
        who: "Astarion, two crossbows",
        title: "Swords Bard with a crossbow in each hand",
        pitch: "Flourishes with the main hand, and two more shots with Thief's two bonus actions. Nothing in it waits for a long rest.",
        scores: [8, 17, 14, 8, 10, 16],
        steps: &[("Bard", "College of Swords", 6), ("Rogue", "Thief", 3), ("Fighter", "", 2), ("Rogue", "Thief", 1)],
        feats: &[(4, "Sharpshooter", "Turn its -5 to hit, +10 damage on"), (12, "Ability Improvement", "Dexterity +2")],
        picks: &[(1, &["Healing Word", "Longstrider", "Faerie Fire", "Dissonant Whispers"]), (3, &["Two-Weapon Fighting", "Slashing Flourish (Ranged)", "Invisibility"]), (5, &["Hypnotic Pattern"]), (10, &["Archery"])],
        gear: &[
            (1, &[
                ("Firestoker", "a hand crossbow for one hand. Any plain one will do for the other"),
                ("Gloves of Archery", "+2 damage a shot, on four shots"),
                ("Caustic Band", "+2 acid on every hit"),
                ("Haste Helm", "movement to get to high ground"),
            ]),
            (2, &[
                ("Hellfire Hand Crossbow", "+2. Yurgir has it"),
                ("Ne'er Misser", "+1 for the other hand, with a Magic Missile that needs no slot"),
                ("Risky Ring", "advantage on every attack. Saves get worse, so take it off when enemies cast. Pays back Sharpshooter's -5"),
                ("Dark Justiciar Gauntlets", "+1d4 necrotic on every hit"),
                ("Marksmanship Hat", "+1 to hit with crossbows"),
                ("Yuan-ti Scale Mail", "all of his Dexterity counts, and it doesn't hurt Stealth"),
            ]),
            (3, &[
                ("Hand Crossbow +2", "the second +2 one"),
                ("Helldusk Gloves", "+1d6 fire on every hit, on four shots"),
                ("Mask of Soul Perception", "+2 to hit, and he acts earlier"),
                ("Armour of Agility", "AC 22 with his Dexterity, and +2 on every save"),
                ("Shade-Slayer Cloak", "crits on one number lower on the shot from hiding"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Helldusk Boots", "turns a failed save into a success, once a turn as a reaction"),
            ]),
        ],
        style: Some(Style::Pair),
        play: &[
            "Level 5 is weak, with one attack a turn. Play him as a Fighter until level 6, then let Withers turn him into this",
            "Put a hand crossbow in each hand. The off hand shoots with a bonus action, and Thief gives two of those",
            "Two-Weapon Fighting at Bard 3 adds Dexterity to the off hand's damage",
            "Slashing Flourish shoots twice with the main hand. Click the same enemy twice",
            "Sharpshooter works for both hands, so leave it on",
            "Trigger Sneak Attack once a turn. An ally next to the target is enough",
            "Every fight is as good as the first one, as long as you short rest. The longbow plan is better right after a long rest",
        ],
    },

    Build {
        who: "Astarion, balanced",
        title: "Crossbow bard who can also open the door",
        pitch: "Starts as a rogue, so locks, traps and lies work from level 1. Still flourishes, still shoots with both hands.",
        scores: [8, 17, 14, 8, 10, 16],
        steps: &[("Rogue", "Thief", 1), ("Bard", "College of Swords", 8), ("Rogue", "Thief", 3)],
        feats: &[(5, "Sharpshooter", "Turn its -5 to hit, +10 damage on"), (9, "Ability Improvement", "Dexterity +2"), (12, "Tough", "24 more HP")],
        picks: &[(2, &["Healing Word", "Longstrider"]), (4, &["Two-Weapon Fighting", "Slashing Flourish (Ranged)", "Invisibility"]), (6, &["Hypnotic Pattern"]), (8, &["Freedom of Movement"])],
        gear: &[
            (1, &[
                ("Firestoker", "a hand crossbow for one hand. Any plain one will do for the other"),
                ("Gloves of Archery", "+2 damage a shot"),
                ("Caustic Band", "+2 acid on every hit"),
                ("Emerald Ring", "+3 m movement, where the damage plan has a Risky Ring"),
                ("Haste Helm", "movement in the first turns"),
            ]),
            (2, &[
                ("Hellfire Hand Crossbow", "+2. Yurgir has it"),
                ("Ne'er Misser", "+1 for the other hand, with a Magic Missile that needs no slot"),
                ("Dark Justiciar Gauntlets", "+1d4 necrotic on every hit"),
                ("Yuan-ti Scale Mail", "all of his Dexterity counts, and it doesn't hurt Stealth"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Hand Crossbow +2", "the second +2 one"),
                ("Helldusk Gloves", "+1d6 fire on every hit"),
                ("Mask of Soul Perception", "+2 to hit, and he acts earlier"),
                ("Armour of Agility", "all of Dexterity counts for AC, and +2 on every save"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Helldusk Boots", "can't be knocked prone, rough ground doesn't slow, and a failed save can be turned around"),
            ]),
        ],
        style: Some(Style::Pair),
        play: &[
            "Put rogue expertise in Sleight of Hand and Persuasion, and the bard's in Deception and Perception",
            "Extra Attack comes at level 7. Until then the second crossbow makes up for it",
            "Defensive Flourish is +4 AC for a turn, when something gets too close",
            "He's the one who should start conversations",
        ],
    },

    Build {
        who: "Astarion, survivor",
        title: "Thief whose worst roll is a 10",
        pitch: "The one for locks, traps, lies and interrogations. Reliable Talent makes every die at least a 10 on skills he knows.",
        scores: [8, 17, 14, 8, 12, 15],
        steps: &[("Rogue", "Thief", 12)],
        feats: &[(4, "Actor", "Charisma +1. Deception counts proficiency twice"), (8, "Mobile", "+3 m movement, and leaving melee is free after an attack"), (10, "Ability Improvement", "Dexterity +2"), (12, "Tough", "24 more HP")],
        picks: &[],
        gear: &[
            (1, &[
                ("Firestoker", "a hand crossbow for one hand"),
                ("Gloves of Thievery", "advantage on locks and pickpocketing"),
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Disintegrating Night Walkers", "can't slip on grease or ice, can't be webbed, and Misty Step"),
                ("Haste Helm", "more movement for the first three turns"),
            ]),
            (2, &[
                ("Hellfire Hand Crossbow", "+2. Yurgir has it"),
                ("Ring of Geniality", "+1 Persuasion and Deception"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Jannath's Hat", "advantage on Persuasion and Deception. It's in the bank's vaults"),
                ("Elegant Studded Leather", "AC 14 plus Dexterity, acts earlier, and can cast Shield"),
                ("Amulet of Greater Health", "Constitution 23: the most HP one item gives, and advantage on those saves"),
            ]),
        ],
        style: None,
        play: &[
            "Put Rogue expertise in Persuasion and Sleight of Hand, then Deception is already doubled by Actor",
            "Start the conversation with him. The one who talks is the one who rolls",
            "Someone else casts Guidance on him first: +1d4 on every check, and it's free",
            "Reliable Talent comes at Rogue 11. Until then keep inspiration for the big rolls",
            "Two bonus actions means Dash twice and still attack. Hide for advantage, so a natural 1 is 1 in 400",
            "Evasion at level 7: half damage becomes none when he makes a Dexterity save",
        ],
    },
    Build {
        who: "Karlach",
        title: "Berserker thrower",
        pitch: "Throws a weapon that flies back, up to four times a turn. Tavern Brawler counts Strength twice, so she hardly ever misses.",
        scores: [17, 14, 16, 8, 10, 8],
        steps: &[("Barbarian", "Berserker", 5), ("Rogue", "Thief", 4), ("Fighter", "Battle Master", 3)],
        feats: &[(4, "Tavern Brawler", "Strength +1"), (9, "Ability Improvement", "Strength +2")],
        picks: &[(10, &["Defence"]), (12, &["Precision Attack", "Trip Attack", "Menacing Attack"])],
        gear: &[
            (1, &[
                ("Returning Pike", "the only weapon in act 1 and 2 that surely flies back"),
                ("Gloves of Uninhibited Kushigo", "+1d4 on every throw"),
                ("Ring of Flinging", "+1d4 on every throw"),
                ("Caustic Band", "+2 acid on every hit, throws too"),
                ("Haste Helm", "movement to line up throws"),
            ]),
            (2, &[
                ("The Mighty Cloth", "+2 Strength, which Tavern Brawler counts twice. Works with Unarmoured Defence"),
                ("Marksmanship Hat", "+1 to hit with throws"),
            ]),
            (3, &[
                ("Nyrulna", "+3, flies back, and every throw bursts for 3d4 thunder. Keep friends 6 m away"),
                ("Gauntlets of Frost Giant Strength", "Strength 23, counted twice. No more elixirs"),
                ("Amulet of Greater Health", "Constitution 23, which also raises her AC without armour"),
                ("Bonespike Garb", "takes 2 less from every hit. The gauntlets already give the Strength the old cloth did"),
                ("Bonespike Boots", "+1 AC and saves without armour, and longer jumps"),
                ("Scabby Pugilist Circlet", "+2 damage with two enemies around her"),
                ("Cloak of Displacement", "enemies have disadvantage until they hit her once"),
            ]),
        ],
        style: Some(Style::Throw),
        play: &[
            "Frenzy on turn one, then throw with your action",
            "Frenzied Throw uses the bonus action and knocks the target prone. Thief gives a second one",
            "Drink a strength elixir every long rest, it raises hit chance and damage twice over",
            "Dwarven Thrower's extra damage only works for dwarves",
            "Fighter 11 / War Cleric 1 throws harder in the first fight of the day and softer in every one after. Over a day it's a tie, so she stays a barbarian",
        ],
    },
    Build {
        who: "Karlach, balanced",
        title: "Berserker thrower with a third feat",
        pitch: "The same throws, minus one bonus action, plus a lot more to hit before she drops.",
        scores: [17, 14, 16, 8, 10, 8],
        steps: &[("Barbarian", "Berserker", 8), ("Fighter", "Battle Master", 4)],
        feats: &[(4, "Tavern Brawler", "Strength +1"), (8, "Ability Improvement", "Strength +2"), (12, "Tough", "24 more HP")],
        picks: &[(9, &["Duelling"]), (11, &["Precision Attack", "Trip Attack", "Menacing Attack"])],
        gear: &[
            (1, &[
                ("Returning Pike", "the only weapon in act 1 and 2 that surely flies back"),
                ("Gloves of Uninhibited Kushigo", "+1d4 on every throw"),
                ("Ring of Flinging", "+1d4 on every throw"),
                ("Emerald Ring", "+3 m movement"),
                ("Haste Helm", "movement in the first turns"),
            ]),
            (2, &[
                ("The Mighty Cloth", "+2 Strength, and she can't be pushed. Works with Unarmoured Defence"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Nyrulna", "+3, flies back, bursts for 3d4 thunder, and +3 m movement"),
                ("Gauntlets of Frost Giant Strength", "Strength 23, counted twice"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Bonespike Garb", "2 less from every hit, and 15 temporary HP each rage"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Helldusk Boots", "can't be knocked prone, rough ground doesn't slow, and a failed save can be turned around"),
            ]),
        ],
        style: Some(Style::Throw),
        play: &[
            "Frenzy on turn one, then throw with your action and once more with the bonus action",
            "Rough ground is less of a problem for someone who throws. Stay out of it",
            "Enemies that reach her can be stabbed by hand, with Reckless Attack",
        ],
    },
    Build {
        who: "Karlach, survivor",
        title: "Bear Heart, too angry to die",
        pitch: "Half damage from everything but psychic while raging, on top of more HP than any other plan here.",
        scores: [17, 14, 16, 8, 10, 8],
        steps: &[("Barbarian", "Wildheart", 12)],
        feats: &[(4, "Tough", "24 more HP by level 12"), (8, "Mobile", "+3 m movement, and leaving melee is free after an attack"), (12, "Ability Improvement", "Strength +2")],
        picks: &[(3, &["Bear Heart"]), (6, &["Aspect of the Beast: Crocodile"]), (10, &["Aspect of the Beast: Elk"])],
        gear: &[
            (1, &[
                ("Everburn Blade", "from the very first fight, if you get Zhalk to drop it"),
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Hoarfrost Boots", "can't slip on ice. Grease still needs a save"),
                ("Haste Helm", "more movement for the first three turns"),
                ("Amulet of Misty Step", "out of a surface, or off a ledge, without touching it"),
            ]),
            (2, &[
                ("The Mighty Cloth", "can't be pushed, and +2 Strength. Works with Unarmoured Defence"),
                ("Ring of Free Action", "grease, mud and webs don't slow, and no paralysis"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Balduran's Giantslayer", "+3, and her Strength counts twice"),
                ("Gauntlets of Frost Giant Strength", "Strength 23"),
                ("Bonespike Garb", "2 less from every hit, and 15 temporary HP each rage"),
                ("Helldusk Boots", "can't be pushed or knocked prone at all, rough ground doesn't slow, and a reaction turns a failed save into a success"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Amulet of Greater Health", "Constitution 23: the most HP one item gives, and advantage on those saves"),
            ]),
        ],
        style: None,
        play: &[
            "Rage on turn one, every fight. All her toughness hangs on it, and it ends if she neither attacks nor gets hit",
            "Aspect of the Crocodile gives advantage against slipping, even when she isn't raging",
            "Reckless Attack every turn. Enemies get advantage back, but they only do half",
            "Relentless Rage at level 11: the hit that would drop her leaves her at 1 HP",
            "Fast Movement needs no heavy armour, so never put any on",
        ],
    },
    Build {
        who: "Minthara",
        title: "Vengeance smiter with a war god",
        pitch: "Every hit carries a Divine Smite. War cleric adds three bonus action swings and more spell slots, Fighter adds Action Surge.",
        scores: [16, 10, 14, 8, 8, 17],
        steps: &[("Paladin", "Oath of Vengeance", 5), ("Cleric", "War Domain", 1), ("Paladin", "Oath of Vengeance", 1), ("Fighter", "", 2), ("Cleric", "War Domain", 3)],
        feats: &[(4, "Great Weapon Master", "Turn its -5 to hit, +10 damage on"), (12, "Ability Improvement", "Charisma +2")],
        picks: &[(2, &["Great Weapon Fighting"]), (6, &["Guidance", "Bless", "Healing Word"]), (8, &["Defence"]), (11, &["Hold Person", "Aid"])],
        gear: &[
            (1, &[
                ("Svartlebee's Woundseeker", "+1d4 to hit anyone already hurt"),
                ("Gloves of the Growling Underdog", "advantage with two enemies around her"),
                ("Adamantine Splint Armour", "no crits on her, and 2 less from every hit. Made at the Adamantine Forge"),
                ("Caustic Band", "+2 acid on every hit"),
                ("Haste Helm", "movement to reach the first target"),
            ]),
            (2, &[
                ("Risky Ring", "advantage on every attack, so more crits to smite on. Her aura makes up for the worse saves"),
                ("Dark Justiciar Gauntlets", "+1d4 necrotic on every hit"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Balduran's Giantslayer", "+3, and her Strength counts twice. Ansur has it"),
                ("Gauntlets of Frost Giant Strength", "Strength 23. She starts at 16, so it's worth more on her than on anyone"),
                ("Horns of the Berserker", "+2 to hit anyone already hurt, +2 damage while she isn't at full health"),
                ("Armour of Persistence", "AC 20, and half damage from weapons"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Cloak of Displacement", "enemies have disadvantage until they hit her once"),
                ("Helldusk Boots", "turns a failed save into a success, once a turn as a reaction"),
            ]),
        ],
        style: Some(Style::TwoHanded),
        play: &[
            "Set Divine Smite to ask on a hit, and spend slots on crits first: a crit doubles the smite dice",
            "Hold Person makes every hit from up close a crit. Then smite",
            "Paladin 6 gives nearby allies your Charisma bonus on saving throws",
            "Vow of Enmity gives advantage, which pays back Great Weapon Master's -5",
            "War Priest goes off by itself: the attack after her last one costs the bonus action and a charge",
            "She burns out in one fight, so take her to the boss rested. Later in the day she does about half",
        ],
    },

    Build {
        who: "Minthara, balanced",
        title: "Ancients paladin with a cleric's kit",
        pitch: "Smites a little less hard and heals a lot better, and the party gets both auras.",
        scores: [16, 10, 14, 8, 8, 17],
        steps: &[("Paladin", "Oath of the Ancients", 8), ("Cleric", "War Domain", 4)],
        feats: &[(4, "Great Weapon Master", "Turn its -5 to hit, +10 damage on"), (8, "Ability Improvement", "Charisma +2"), (12, "Tough", "24 more HP")],
        picks: &[(2, &["Great Weapon Fighting"]), (9, &["Guidance", "Bless", "Healing Word"]), (11, &["Aid", "Hold Person"])],
        gear: &[
            (1, &[
                ("Svartlebee's Woundseeker", "+1d4 to hit anyone already hurt"),
                ("Gloves of the Growling Underdog", "advantage with two enemies around her"),
                ("Adamantine Splint Armour", "no crits on her, and 2 less from every hit"),
                ("Caustic Band", "+2 acid on every hit"),
                ("Emerald Ring", "+3 m movement, where the damage plan has a Risky Ring"),
                ("Haste Helm", "movement in the first turns"),
            ]),
            (2, &[
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Balduran's Giantslayer", "+3, and her Strength counts twice"),
                ("Gauntlets of Frost Giant Strength", "Strength 23, so her feats can go elsewhere"),
                ("Armour of Persistence", "AC 20, and half damage from weapons"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Helldusk Boots", "can't be knocked prone, rough ground doesn't slow, and a failed save can be turned around"),
            ]),
        ],
        style: Some(Style::TwoHanded),
        play: &[
            "Slots for crits first, for Healing Word second",
            "Keep the party within 3 m when casters are around",
            "Persuasion and Intimidation at level 1, she's a good second talker",
        ],
    },
    Build {
        who: "Minthara, survivor",
        title: "Ancients paladin, the party's umbrella",
        pitch: "Her aura adds Charisma to every save, for her and whoever stays close. That covers slipping, spells and traps at once.",
        scores: [16, 10, 14, 8, 8, 17],
        steps: &[("Paladin", "Oath of the Ancients", 12)],
        feats: &[(4, "Ability Improvement", "Charisma +2"), (8, "Tough", "24 more HP by level 12"), (12, "Ability Improvement", "Charisma +1, Constitution +1")],
        picks: &[(2, &["Defence"])],
        gear: &[
            (1, &[
                ("Blood of Lathander", "+3, and heals her once when she drops"),
                ("Adamantine Splint Armour", "no crits on her, and 2 less from every hit"),
                ("Safeguard Shield", "+1 on every save"),
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Haste Helm", "more movement for the first three turns"),
                ("Amulet of Misty Step", "out of a surface, or off a ledge, without touching it"),
            ]),
            (2, &[
                ("Ketheric's Shield", "advantage on Dexterity saves, the ones that keep you standing. +1 spell save DC"),
                ("Ring of Geniality", "+1 Persuasion and Deception"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Birthright", "+2 Charisma, up to 22. Goes into the aura and into talking"),
                ("Armour of Persistence", "AC 20, half damage from weapons, and 2 less on top"),
                ("Helldusk Boots", "can't be pushed or knocked prone at all, rough ground doesn't slow, and a reaction turns a failed save into a success"),
                ("Amulet of Greater Health", "Constitution 23: the most HP one item gives, and advantage on those saves"),
            ]),
        ],
        style: None,
        play: &[
            "Keep everyone within 3 m when the floor or a caster is the problem",
            "Aura of Warding at level 7: the party takes half damage from spells",
            "Take Persuasion and Intimidation at level 1. She's your second-best talker",
            "Shield and one-handed mace, not a two-hander. She's here to stand",
            "Lay on Hands and Misty Step both work on someone stuck in a bad spot: heal them, or go get them",
        ],
    },
    Build {
        who: "Wyll",
        title: "Sorlock",
        pitch: "Eldritch Blast twice a turn, three times with Action Surge. Each beam adds Charisma, and every bonus from gear counts per beam.",
        scores: [8, 14, 16, 8, 10, 17],
        steps: &[("Warlock", "The Fiend", 2), ("Sorcerer", "Draconic Bloodline", 8), ("Fighter", "", 2)],
        feats: &[(6, "Ability Improvement", "Charisma +2"), (10, "Ability Improvement", "Charisma +1, Constitution +1")],
        picks: &[(1, &["Eldritch Blast", "Hex"]), (2, &["Agonising Blast", "Repelling Blast"]), (3, &["Shield"]), (5, &["Metamagic: Quickened Spell"]), (7, &["Counterspell", "Haste"]), (11, &["Defence"])],
        gear: &[
            (1, &[
                ("The Spellsparkler", "every beam builds up lightning charges, which come out as extra damage"),
                ("Daredevil Gloves", "+1 to hit with spells, and no penalty for blasting someone next to him"),
                ("The Protecty Sparkswall", "+1 spell save DC, and +1 AC and saves while charged"),
                ("Haste Helm", "movement to keep his distance"),
            ]),
            (2, &[
                ("Potent Robe", "adds Charisma to every beam again. The biggest upgrade he gets. Alfira gives it, if the tieflings in Moonrise get out"),
                ("Risky Ring", "advantage on every beam"),
                ("Callous Glow Ring", "+2 on every beam against anyone standing in light"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Birthright", "+2 Charisma, up to 22. Counts twice with Potent Robe"),
                ("Markoheshkir", "+1 to hit and DC, and one spell without a slot"),
                ("Cloak of The Weave", "+1 to hit and DC"),
                ("Helldusk Gloves", "+1 to hit and DC"),
                ("Rhapsody", "off hand. +1 to hit, damage and DC for each kill, up to +3"),
                ("Amulet of Greater Health", "Constitution 23, and advantage on the saves that keep Hex up"),
                ("Helldusk Boots", "turns a failed save into a success, once a turn as a reaction"),
            ]),
        ],
        style: Some(Style::Blast),
        play: &[
            "Hex the target, blast, then blast again with Quickened Spell",
            "Repelling Blast pushes enemies off ledges, which skips their HP entirely",
            "Turn spare spell slots into sorcery points between fights",
            "The two Fighter levels do as much as two more Sorcerer levels in a rested fight, and more in the others: Action Surge comes back on a short rest",
            "Potent Robe adds Charisma to cantrip damage again. It's the biggest single upgrade",
        ],
    },
    Build {
        who: "Wyll, balanced",
        title: "Half warlock, half sorcerer",
        pitch: "One quickened blast less, but he can talk, and his best slots come back after a short rest.",
        scores: [8, 14, 16, 8, 10, 17],
        steps: &[("Warlock", "The Fiend", 6), ("Sorcerer", "Draconic Bloodline", 6)],
        feats: &[(4, "Ability Improvement", "Charisma +2"), (10, "Ability Improvement", "Charisma +1, Constitution +1")],
        picks: &[(1, &["Eldritch Blast", "Hex"]), (2, &["Agonising Blast", "Repelling Blast"]), (5, &["Beguiling Influence"]), (7, &["Shield"]), (9, &["Metamagic: Quickened Spell"]), (11, &["Counterspell", "Haste"])],
        gear: &[
            (1, &[
                ("The Spellsparkler", "every beam builds up lightning charges"),
                ("Daredevil Gloves", "+1 to hit, and no penalty up close"),
                ("The Protecty Sparkswall", "+1 spell save DC, and +1 AC and saves while charged"),
                ("Emerald Ring", "+3 m movement, where the damage plan has a Risky Ring"),
                ("Haste Helm", "movement in the first turns"),
            ]),
            (2, &[
                ("Potent Robe", "adds Charisma to every beam again, and temporary HP every turn"),
                ("Callous Glow Ring", "+2 on every beam against anyone standing in light"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Birthright", "+2 Charisma, up to 22"),
                ("Markoheshkir", "+1 to hit and DC, and one spell without a slot"),
                ("Helldusk Gloves", "+1 to hit and DC"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Helldusk Boots", "can't be knocked prone, rough ground doesn't slow, and a failed save can be turned around"),
            ]),
        ],
        style: Some(Style::Blast),
        play: &[
            "Quickened Spell is for the turn that has to end the fight",
            "Dark One's Own Luck, from Warlock 6: +1d10 on a check. Switch it on before the talk",
            "Counterspell from warlock slots, Shield from sorcerer ones",
        ],
    },
    Build {
        who: "Wyll, survivor",
        title: "Fiend warlock who talks his way out",
        pitch: "The best at conversations without a rogue: high Charisma, both talking skills, and 1d10 on a check when it matters.",
        scores: [10, 14, 14, 8, 12, 17],
        steps: &[("Warlock", "The Fiend", 12)],
        feats: &[(4, "Ability Improvement", "Charisma +2"), (8, "Actor", "Charisma +1. Deception counts proficiency twice"), (12, "Tough", "24 more HP")],
        picks: &[(1, &["Eldritch Blast", "Friends"]), (2, &["Beguiling Influence", "Repelling Blast"])],
        gear: &[
            (1, &[
                ("The Protecty Sparkswall", "+1 spell save DC"),
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Hoarfrost Boots", "can't slip on ice. Grease still needs a save"),
                ("Haste Helm", "more movement for the first three turns"),
                ("Amulet of Misty Step", "out of a surface, or off a ledge, without touching it"),
            ]),
            (2, &[
                ("Potent Robe", "temporary HP every turn, +1 AC, and more damage on each beam"),
                ("Ring of Geniality", "+1 Persuasion and Deception"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Birthright", "+2 Charisma, up to 22"),
                ("Helldusk Gloves", "+1 to hit and DC"),
                ("Helldusk Boots", "can't be pushed or knocked prone at all, rough ground doesn't slow, and a reaction turns a failed save into a success"),
                ("Amulet of Greater Health", "Constitution 23: the most HP one item gives, and advantage on those saves"),
            ]),
        ],
        style: None,
        play: &[
            "Beguiling Influence gives Persuasion and Deception, so take other skills at level 1",
            "Dark One's Own Luck, from level 6: +1d10 on a check. Switch it on before the talk, it's back after a short rest",
            "For an interrogation: Guidance from a friend, his 1d10, then inspiration if it still fails",
            "Friends gives advantage, but they'll know after. Only on people you won't meet again",
            "Tyrannical Jackboots are +1 on every Charisma check. Put them on for the talk, then change back",
            "Repelling Blast pushes enemies into the bad floor instead of you",
        ],
    },
    Build {
        who: "Shadowheart",
        title: "Light cleric with Radiating Orbs",
        pitch: "Walks into a crowd with Spirit Guardians up. Radiant damage stacks orbs that make enemies miss almost everything.",
        scores: [10, 14, 16, 8, 17, 8],
        steps: &[("Cleric", "Light Domain", 12)],
        feats: &[(4, "War Caster", "Keeps Spirit Guardians up"), (8, "Ability Improvement", "Wisdom +2"), (12, "Ability Improvement", "Wisdom +1, Constitution +1")],
        picks: &[(1, &["Sacred Flame", "Guidance", "Bless"]), (3, &["Spiritual Weapon", "Aid"]), (5, &["Spirit Guardians", "Fireball"]), (9, &["Destructive Wave"]), (11, &["Heroes' Feast", "Heal"])],
        gear: &[
            (1, &[
                ("Blood of Lathander", "blinds undead and fiends around her, and heals her when she drops"),
                ("Luminous Armour", "every bit of radiant damage bursts and hands out orbs. The heart of this build"),
                ("Holy Lance Helm", "enemies that miss her can take radiant damage, which can set off the armour"),
                ("Gloves of Belligerent Skies", "radiant damage also knocks enemies prone in the end"),
                ("Adamantine Shield", "no crits on her"),
                ("The Whispering Promise", "anyone she heals gets +1d4 to hit and on saves"),
            ]),
            (2, &[
                ("Luminous Gloves", "two more turns of orbs each time she deals radiant damage"),
                ("Callous Glow Ring", "+2 against anyone standing in light, Spirit Guardians too"),
                ("Coruscation Ring", "orbs from every spell while she stands in light"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Amulet of The Devout", "+2 spell save DC, and one more Channel Divinity"),
                ("Viconia's Walking Fortress", "AC +3, and spells aimed at her have disadvantage"),
                ("Cloak of The Weave", "+1 spell save DC"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, and it heals 2 a turn"),
                ("Helldusk Boots", "walk through anything, and turn a failed save into a success"),
            ]),
        ],
        style: None,
        play: &[
            "Spirit Guardians on turn one, set to radiant, then walk through as many enemies as you can",
            "Outside of that: Bless on your three best attackers",
            "Use Warding Flare on the attack that would hurt most",
            "Aid at the highest slot after every long rest, it lasts all day",
        ],
    },
    Build {
        who: "Shadowheart, balanced",
        title: "Light cleric who keeps her spell up",
        pitch: "The orbs and Spirit Guardians stay. The holes in her defence don't.",
        scores: [10, 14, 15, 8, 17, 10],
        steps: &[("Cleric", "Light Domain", 12)],
        feats: &[(4, "Resilient", "Constitution +1, and its saves"), (8, "Ability Improvement", "Wisdom +2"), (12, "Tough", "24 more HP")],
        picks: &[(1, &["Sacred Flame", "Guidance", "Bless"]), (3, &["Spiritual Weapon", "Aid"]), (5, &["Spirit Guardians"]), (7, &["Death Ward", "Freedom of Movement"]), (11, &["Heroes' Feast", "Heal"])],
        gear: &[
            (1, &[
                ("Blood of Lathander", "blinds undead and fiends around her, and heals her when she drops"),
                ("Luminous Armour", "radiant damage bursts and hands out orbs"),
                ("Adamantine Shield", "no crits on her"),
                ("The Whispering Promise", "anyone she heals gets +1d4 to hit and on saves"),
                ("Emerald Ring", "+3 m movement"),
                ("Haste Helm", "movement in the first turns"),
            ]),
            (2, &[
                ("Luminous Gloves", "two more turns of orbs each time she deals radiant damage"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Amulet of The Devout", "+2 spell save DC, and one more Channel Divinity"),
                ("Viconia's Walking Fortress", "AC +3, and advantage on saves against spells"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Helldusk Boots", "can't be knocked prone, rough ground doesn't slow, and a failed save can be turned around"),
            ]),
        ],
        style: None,
        play: &[
            "Spirit Guardians on turn one, then walk",
            "A turn spent on Heal or Healing Word is fine in this one",
            "Bless instead of Spirit Guardians when there's only one big enemy",
        ],
    },
    Build {
        who: "Shadowheart, survivor",
        title: "Life cleric, the safety net",
        pitch: "Nobody stays down on her watch. She hands out the buffs the other builds lean on.",
        scores: [14, 12, 14, 8, 17, 10],
        steps: &[("Cleric", "Life Domain", 12)],
        feats: &[(4, "War Caster", "Advantage on saves to keep a spell up"), (8, "Ability Improvement", "Wisdom +2"), (12, "Tough", "24 more HP")],
        picks: &[(1, &["Guidance", "Resistance", "Bless", "Sanctuary"]), (3, &["Aid", "Enhance Ability"]), (7, &["Freedom of Movement", "Death Ward"]), (11, &["Heroes' Feast"])],
        gear: &[
            (1, &[
                ("Blood of Lathander", "+3, and heals her once when she drops"),
                ("Adamantine Splint Armour", "no crits on her, and 2 less from every hit"),
                ("The Whispering Promise", "anyone she heals gets +1d4 to hit and on saves"),
                ("Safeguard Shield", "+1 on every save"),
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Haste Helm", "more movement for the first three turns"),
            ]),
            (2, &[
                ("Ketheric's Shield", "advantage on Dexterity saves, the ones that keep you standing. +1 spell save DC"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Armour of Persistence", "AC 20, half damage from weapons, and 2 less on top"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Boots of Persistence", "+3 m movement, nothing slows it, no paralysis, +1 Dexterity saves"),
                ("Amulet of Greater Health", "Constitution 23: the most HP one item gives, and advantage on those saves"),
            ]),
        ],
        style: None,
        play: &[
            "Every morning: Aid at the highest slot, Death Ward on the one who dies most, Heroes' Feast from level 11",
            "Freedom of Movement on whoever has to cross ice, grease or webs",
            "Guidance before every check, for anyone. Enhance Ability gives advantage on top",
            "Bless is +1d4 to hit and on saves, for three people. It beats most of what she could do to an enemy",
            "If someone goes down in fire or acid, pull them up with Healing Word from outside it",
        ],
    },
    Build {
        who: "Gale",
        title: "Evoker",
        pitch: "Area spells that never hurt your own party, and Magic Missile that never misses.",
        scores: [8, 14, 16, 17, 10, 8],
        steps: &[("Wizard", "Evocation", 12)],
        feats: &[(4, "Ability Improvement", "Intelligence +2"), (8, "Ability Improvement", "Intelligence +1, Constitution +1"), (12, "Alert", "Act before the enemy groups up")],
        picks: &[(1, &["Magic Missile", "Shield", "Fire Bolt", "Mage Armour"]), (3, &["Misty Step"]), (5, &["Fireball", "Counterspell", "Haste"]), (7, &["Ice Storm"]), (9, &["Cone of Cold"]), (11, &["Chain Lightning", "Globe of Invulnerability"])],
        gear: &[
            (1, &[
                ("Melf's First Staff", "+1 to hit and DC"),
                ("Psychic Spark", "one more dart in every Magic Missile"),
                ("Hat of Fire Acuity", "fire damage makes his next spells harder to resist. One Scorching Ray stacks it up"),
                ("The Protecty Sparkswall", "+1 spell save DC"),
                ("Daredevil Gloves", "+1 to hit with spells"),
            ]),
            (2, &[
                ("Ne'er Misser", "a Magic Missile without a spell slot, from the ranged slot"),
                ("Callous Glow Ring", "+2 on every dart against anyone standing in light"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Markoheshkir", "+1 to hit and DC, and one spell without a slot"),
                ("Hood of the Weave", "+2 to hit and DC. Keep Hat of Fire Acuity if you mostly cast fire"),
                ("Robe of the Weave", "+1 to hit and DC, and +2 AC"),
                ("Cloak of The Weave", "+1 to hit and DC"),
                ("Amulet of The Devout", "+2 spell save DC. It isn't only for clerics"),
                ("Helldusk Gloves", "+1 to hit and DC"),
            ]),
        ],
        style: None,
        play: &[
            "Drop Fireball on your own melee. Sculpt Spells keeps them safe",
            "From level 10, Empowered Evocation adds Intelligence to evocation damage",
            "Make enemies wet first, then lightning or cold does double damage",
            "Learn every scroll you find. Keep Counterspell ready for bosses",
        ],
    },
    Build {
        who: "Gale, balanced",
        title: "Abjurer with a shell",
        pitch: "Fireball works the same for every wizard. The ward takes the hits that come back.",
        scores: [8, 14, 15, 17, 12, 8],
        steps: &[("Wizard", "Abjuration", 12)],
        feats: &[(4, "Resilient", "Constitution +1, and its saves"), (8, "Ability Improvement", "Intelligence +2"), (12, "Tough", "24 more HP")],
        picks: &[(1, &["Magic Missile", "Shield", "Mage Armour", "Longstrider"]), (3, &["Misty Step"]), (5, &["Fireball", "Counterspell", "Haste"]), (9, &["Cone of Cold"]), (11, &["Chain Lightning", "Globe of Invulnerability"])],
        gear: &[
            (1, &[
                ("Melf's First Staff", "+1 to hit and DC"),
                ("The Protecty Sparkswall", "+1 spell save DC"),
                ("Daredevil Gloves", "+1 to hit with spells"),
                ("Disintegrating Night Walkers", "can't slip on grease or ice, and Misty Step"),
                ("Emerald Ring", "+3 m movement"),
                ("Haste Helm", "movement in the first turns"),
            ]),
            (2, &[
                ("Callous Glow Ring", "+2 against anyone standing in light"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Markoheshkir", "+1 to hit and DC, and one spell without a slot"),
                ("Robe of Supreme Defences", "while concentrating, Intelligence is added to every save, and +1 AC"),
                ("Hood of the Weave", "+2 to hit and DC"),
                ("Helldusk Gloves", "+1 to hit and DC"),
                ("Amulet of The Devout", "+2 spell save DC. It isn't only for clerics"),
            ]),
        ],
        style: None,
        play: &[
            "Mage Armour in the morning is an abjuration spell, so it starts the ward",
            "Shield and Counterspell charge the ward again",
            "No Sculpt Spells here: Fireball does hurt your own melee. Aim before they walk in",
        ],
    },
    Build {
        who: "Gale, survivor",
        title: "Diviner who already knows the roll",
        pitch: "Two dice a day are rolled in advance. Use a high one on your own save, or a low one on theirs.",
        scores: [10, 14, 14, 17, 12, 8],
        steps: &[("Wizard", "Divination", 12)],
        feats: &[(4, "Lucky", "Three rerolls a day, on top of Portent"), (8, "Ability Improvement", "Intelligence +2"), (12, "Tough", "24 more HP")],
        picks: &[(1, &["Longstrider", "Shield", "Feather Fall", "Mage Armour", "Grease"]), (2, &["Portent"]), (3, &["Misty Step"]), (5, &["Counterspell", "Haste"]), (7, &["Dimension Door"])],
        gear: &[
            (1, &[
                ("Melf's First Staff", "+1 to hit and DC"),
                ("The Protecty Sparkswall", "+1 spell save DC"),
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Disintegrating Night Walkers", "can't slip on grease or ice, can't be webbed, and Misty Step"),
                ("Haste Helm", "more movement for the first three turns"),
            ]),
            (2, &[
                ("Ring of Free Action", "grease, mud and webs don't slow, and no paralysis"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Robe of Supreme Defences", "while concentrating, Intelligence is added to every save, and +1 AC"),
                ("The Pointy Hat", "adds his Intelligence to Persuasion"),
                ("Helldusk Boots", "can't be pushed or knocked prone at all, rough ground doesn't slow, and a reaction turns a failed save into a success"),
                ("Amulet of Greater Health", "Constitution 23: the most HP one item gives, and advantage on those saves"),
            ]),
        ],
        style: None,
        play: &[
            "Longstrider on everyone after each long rest: +3 m, no concentration, and it lasts all day",
            "A Portent die works on saves and attacks, not on dialogue checks",
            "Keep a concentration spell up from act 3. The robe turns it into a big bonus on every save",
            "Fly over the bad floor, or Dimension Door past it with one friend",
            "Now you're the one with Grease. Put it under them",
        ],
    },
    Build {
        who: "Halsin",
        title: "Moon druid brawler",
        pitch: "A second and third health bar that hits hard. Tavern Brawler works in beast forms.",
        scores: [8, 14, 16, 8, 17, 10],
        steps: &[("Druid", "Circle of the Moon", 12)],
        feats: &[(4, "Tavern Brawler", "Constitution +1"), (8, "Ability Improvement", "Wisdom +2"), (12, "Resilient", "Constitution, for concentration")],
        picks: &[(1, &["Guidance", "Healing Word"]), (3, &["Moonbeam", "Spike Growth"]), (5, &["Call Lightning"]), (9, &["Conjure Elemental"]), (11, &["Heroes' Feast"])],
        gear: &[
            (1, &[
                ("Shapeshifter's Boon Ring", "+1d4 on every check while changed"),
                ("Haste Helm", "movement before he changes"),
            ]),
            (2, &[
                ("Cloak of Protection", "+1 AC and saves"),
                ("Khalid's Gift", "+1 Wisdom, if Jaheira doesn't need it"),
            ]),
            (3, &[
                ("Armour of Moonbasking", "22 temporary HP each time he changes, +2 AC and advantage against spells. It keeps working in beast form"),
                ("Shapeshifter Hat", "one more Wild Shape a day"),
                ("Amulet of The Devout", "+2 DC for the spell he casts before changing"),
                ("Cloak of The Weave", "+1 DC for the same"),
            ]),
        ],
        style: None,
        play: &[
            "Cast a concentration spell first, then change shape. It keeps going",
            "Owlbear from level 6, and Myrmidons from level 10. Tavern Brawler only counts for the Earth one",
            "Losing a form only costs the form, so stand in front",
            "Heroes' Feast after every long rest from level 11",
        ],
    },
    Build {
        who: "Halsin, balanced",
        title: "Moon druid who stays useful as an elf",
        pitch: "Bear when it's needed, caster when it isn't, and neither loses its spell.",
        scores: [8, 14, 15, 8, 17, 12],
        steps: &[("Druid", "Circle of the Moon", 12)],
        feats: &[(4, "Resilient", "Constitution +1, and its saves"), (8, "Ability Improvement", "Wisdom +2"), (12, "Tough", "24 more HP")],
        picks: &[(1, &["Guidance", "Healing Word", "Longstrider"]), (3, &["Moonbeam", "Spike Growth"]), (5, &["Call Lightning"]), (7, &["Freedom of Movement"]), (11, &["Heroes' Feast"])],
        gear: &[
            (1, &[
                ("Shapeshifter's Boon Ring", "+1d4 on every check while changed"),
                ("Emerald Ring", "+3 m movement"),
                ("Hoarfrost Boots", "can't slip on ice. Grease still needs a save"),
                ("Haste Helm", "movement in the first turns"),
            ]),
            (2, &[
                ("Cloak of Protection", "+1 AC and saves"),
                ("Khalid's Gift", "+1 Wisdom, if Jaheira doesn't need it"),
            ]),
            (3, &[
                ("Armour of Moonbasking", "22 temporary HP each time he changes, +2 AC and advantage against spells"),
                ("Shapeshifter Hat", "one more Wild Shape a day"),
                ("Boots of Persistence", "+3 m movement, nothing slows, +1 Dexterity saves"),
            ]),
        ],
        style: None,
        play: &[
            "Call Lightning or Moonbeam first, then change. The spell stays up",
            "Myrmidons from level 10, they can't be knocked prone",
            "Without Tavern Brawler the beasts hit less often. Use them to hold a spot, not to race",
        ],
    },
    Build {
        who: "Halsin, survivor",
        title: "Bear with a second and third health bar",
        pitch: "Beast HP goes first, then his own. Two Barbarian levels let the bear rage.",
        scores: [10, 14, 16, 8, 17, 8],
        steps: &[("Druid", "Circle of the Moon", 10), ("Barbarian", "", 2)],
        feats: &[(4, "Tough", "24 more HP by level 12"), (8, "Resilient", "Constitution, for concentration")],
        picks: &[(1, &["Guidance", "Longstrider"]), (3, &["Enhance Ability"]), (7, &["Freedom of Movement"])],
        gear: &[
            (1, &[
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Hoarfrost Boots", "can't slip on ice. Grease still needs a save"),
                ("Haste Helm", "more movement for the first three turns"),
                ("Amulet of Misty Step", "out of a surface, or off a ledge, without touching it"),
            ]),
            (2, &[
                ("Ring of Free Action", "grease, mud and webs don't slow, and no paralysis"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Armour of Moonbasking", "22 temporary HP each time he changes, +2 AC, and advantage against spells. Keeps working in beast form"),
                ("Shapeshifter Hat", "one more Wild Shape a day"),
                ("Amulet of Greater Health", "Constitution 23: the most HP one item gives, and advantage on those saves"),
            ]),
        ],
        style: None,
        play: &[
            "From level 10, change into a Myrmidon. They can't be knocked prone at all",
            "Change before you walk onto the bad floor, not after",
            "Rage works in every shape, as long as he had no heavy armour on when he changed",
            "Danger Sense gives advantage on Dexterity saves, so he stays up on ice and grease as a bear too",
            "Lunar Mend heals the bear with spell slots, as a bonus action",
            "Longstrider before changing: +3 m, no concentration, all day",
        ],
    },
    Build {
        who: "Jaheira",
        title: "Land druid, storm caller",
        pitch: "Controls the floor and calls lightning on wet enemies for double damage, every turn, from one spell slot.",
        scores: [8, 14, 16, 8, 17, 10],
        steps: &[("Druid", "Circle of the Land", 12)],
        feats: &[(4, "War Caster", "Keeps Call Lightning up"), (8, "Ability Improvement", "Wisdom +2"), (12, "Ability Improvement", "Wisdom +1, Constitution +1")],
        picks: &[(1, &["Create or Destroy Water", "Healing Word"]), (3, &["Spike Growth"]), (5, &["Call Lightning"]), (7, &["Ice Storm"]), (9, &["Insect Plague"]), (11, &["Heroes' Feast", "Sunbeam"])],
        gear: &[
            (1, &[
                ("Melf's First Staff", "+1 to hit and DC"),
                ("Gloves of Belligerent Skies", "lightning damage also knocks enemies prone in the end"),
                ("Boots of Elemental Momentum", "movement each time she deals lightning or cold damage"),
                ("Haste Helm", "movement in the first turns"),
            ]),
            (2, &[
                ("Khalid's Gift", "+1 Wisdom, and she can't be cursed. Made for her"),
                ("Yuan-ti Scale Mail", "good AC with no penalty to Stealth"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Markoheshkir", "+1 DC, one spell without a slot, and it can be tuned to lightning"),
                ("Hood of the Weave", "+2 to hit and DC"),
                ("Amulet of The Devout", "+2 spell save DC"),
                ("Armour of Landfall", "+1 spell save DC, and advantage on the saves that keep Call Lightning up"),
                ("Cloak of The Weave", "+1 to hit and DC"),
                ("Helldusk Gloves", "+1 to hit and DC"),
            ]),
        ],
        style: None,
        play: &[
            "Rain first: wet enemies take double lightning and cold damage",
            "Call Lightning again every turn without spending another slot",
            "Spike Growth on a doorway, then push or pull enemies across it",
        ],
    },
    Build {
        who: "Jaheira, balanced",
        title: "Land druid with a soldier's first level",
        pitch: "One Fighter level fixes her saves. She gets her last druid spells one level later.",
        scores: [8, 14, 16, 8, 17, 10],
        steps: &[("Fighter", "", 1), ("Druid", "Circle of the Land", 11)],
        feats: &[(5, "Ability Improvement", "Wisdom +2"), (9, "Mobile", "+3 m movement, and leaving melee is free after an attack")],
        picks: &[(1, &["Defence"]), (2, &["Healing Word", "Longstrider"]), (4, &["Spike Growth"]), (6, &["Call Lightning"]), (8, &["Ice Storm", "Freedom of Movement"]), (12, &["Heroes' Feast"])],
        gear: &[
            (1, &[
                ("Melf's First Staff", "+1 to hit and DC"),
                ("Safeguard Shield", "+1 on every save"),
                ("Emerald Ring", "+3 m movement"),
                ("Vital Conduit Boots", "8 temporary HP with every concentration spell"),
                ("Haste Helm", "movement in the first turns"),
            ]),
            (2, &[
                ("Khalid's Gift", "+1 Wisdom, and she can't be cursed. Made for her"),
                ("Yuan-ti Scale Mail", "all of her Dexterity counts"),
                ("Ketheric's Shield", "advantage on Dexterity saves, +1 spell save DC"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Markoheshkir", "+1 DC, one spell without a slot, and it can be tuned to lightning"),
                ("Armour of Agility", "all of Dexterity counts for AC, and +2 on every save"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Helldusk Gloves", "+1 to hit and DC"),
                ("Boots of Persistence", "+3 m movement, nothing slows, +1 Dexterity saves"),
            ]),
        ],
        style: None,
        play: &[
            "Take the Fighter level first, or the Constitution saves don't come with it",
            "Rain, then Call Lightning, same as before. It just doesn't drop anymore",
            "She can stand in the second row now, so let her",
        ],
    },
    Build {
        who: "Jaheira, survivor",
        title: "Land druid, the ground is hers",
        pitch: "Rough ground doesn't slow her from level 6, and she brings the buffs that keep others upright.",
        scores: [8, 14, 16, 8, 17, 10],
        steps: &[("Druid", "Circle of the Land", 12)],
        feats: &[(4, "Tough", "24 more HP by level 12"), (8, "Ability Improvement", "Wisdom +2"), (12, "Mobile", "+3 m movement")],
        picks: &[(1, &["Guidance", "Longstrider"]), (3, &["Enhance Ability", "Spike Growth"]), (7, &["Freedom of Movement"]), (11, &["Heroes' Feast"])],
        gear: &[
            (1, &[
                ("Vital Conduit Boots", "8 temporary HP with every concentration spell"),
                ("Safeguard Shield", "+1 on every save"),
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Haste Helm", "more movement for the first three turns"),
                ("Amulet of Misty Step", "out of a surface, or off a ledge, without touching it"),
            ]),
            (2, &[
                ("Yuan-ti Scale Mail", "all of her Dexterity counts for AC"),
                ("Khalid's Gift", "+1 Wisdom, and she can't be cursed. Made for her"),
                ("Ketheric's Shield", "advantage on Dexterity saves, the ones that keep you standing. +1 spell save DC"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Armour of Agility", "all of Dexterity counts for AC, and +2 on every save"),
                ("Boots of Persistence", "+3 m movement, nothing slows it, no paralysis, +1 Dexterity saves"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
            ]),
        ],
        style: None,
        play: &[
            "Longstrider on everyone after each long rest: +3 m, no concentration, all day",
            "Spike Growth and Sleet Storm make the floor the enemy's problem. She walks on it, they crawl",
            "Freedom of Movement for the one who has to go in",
            "Enhance Ability before a talk or a lock: advantage on that kind of check, so a natural 1 is 1 in 400",
        ],
    },
    Build {
        who: "Minsc",
        title: "Swords Bard who strikes first",
        pitch: "Flourishes put two arrows into one enemy for each attack. Assassin gives the action back on turn one, so it's all over early.",
        scores: [8, 17, 14, 8, 12, 15],
        steps: &[("Bard", "College of Swords", 8), ("Rogue", "Assassin", 3), ("Cleric", "War Domain", 1)],
        feats: &[(4, "Sharpshooter", "Turn its -5 to hit, +10 damage on"), (8, "Ability Improvement", "Dexterity +2")],
        picks: &[(1, &["Healing Word", "Longstrider"]), (3, &["Slashing Flourish (Ranged)"]), (5, &["Hypnotic Pattern"]), (12, &["Guidance", "Bless"])],
        gear: &[
            (1, &[
                ("Caustic Band", "+2 acid on every hit"),
            ]),
            (2, &[
                ("Risky Ring", "advantage on every attack. Saves get worse, so take it off when enemies cast. Pays back Sharpshooter's -5"),
            ]),
            (3, &[
                ("The Dead Shot", "proficiency counts twice to hit, and it crits on 19. More damage than Gontr Mael"),
                ("Helldusk Gloves", "+1d6 fire on every hit"),
                ("Sarevok's Horned Helmet", "crits on one number lower again, so 18 with the bow above"),
                ("Armour of Agility", "AC 22 with his Dexterity, and +2 on every save"),
                ("Shade-Slayer Cloak", "one number lower again on the shot from hiding"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Helldusk Boots", "turns a failed save into a success, once a turn as a reaction"),
            ]),
        ],
        style: Some(Style::Bow),
        play: &[
            "He joins in act 3, so respec him straight to the end state",
            "The longbow needs the War cleric level, bards and rogues can't use one properly",
            "Hide, then open with flourishes: click the same enemy twice, and Assassin gives the action back",
            "All the inspiration goes into turn one. Short rest brings it back",
            "He's not a ranger anymore in this one. Boo understands. The balanced plan keeps Ranger levels",
        ],
    },

    Build {
        who: "Minsc, balanced",
        title: "Ranger with a few bard tricks",
        pitch: "Ranger first, then flourishes on top. Extra HP, and nothing in it waits for a long rest.",
        scores: [8, 17, 16, 8, 14, 10],
        steps: &[("Ranger", "Gloom Stalker", 4), ("Bard", "College of Swords", 8)],
        feats: &[(4, "Sharpshooter", "Turn its -5 to hit, +10 damage on"), (8, "Ability Improvement", "Dexterity +2"), (12, "Tough", "24 more HP")],
        picks: &[(2, &["Archery", "Longstrider"]), (7, &["Slashing Flourish (Ranged)"]), (11, &["Freedom of Movement"])],
        gear: &[
            (1, &[
                ("Caustic Band", "+2 acid on every hit"),
                ("Emerald Ring", "+3 m movement, where the damage plan has a Risky Ring"),
            ]),
            (2, &[
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("The Dead Shot", "proficiency counts twice to hit, and it crits on 19"),
                ("Helldusk Gloves", "+1d6 fire on every hit"),
                ("Sarevok's Horned Helmet", "crits on one number lower, and he can't be frightened"),
                ("Armour of Agility", "all of Dexterity counts for AC, and +2 on every save"),
                ("Amulet of Greater Health", "Constitution 23: a lot more HP, and advantage on those saves"),
                ("Boots of Persistence", "+3 m movement, nothing slows, +1 Dexterity saves"),
            ]),
        ],
        style: Some(Style::Bow),
        play: &[
            "He joins in act 3, so respec him straight to the end state",
            "Dread Ambusher's extra shot still opens the fight, and Slashing Flourish follows",
            "Defensive Flourish is +4 AC for a turn, when something gets too close",
        ],
    },

    Build {
        who: "Minsc, survivor",
        title: "Ranger with a bear's heart",
        pitch: "Dexterity saves he's trained in, with advantage on them, and half damage in a rage. He stays standing where the others slide.",
        scores: [8, 17, 16, 8, 14, 10],
        steps: &[("Ranger", "Gloom Stalker", 8), ("Barbarian", "Wildheart", 4)],
        feats: &[(4, "Tough", "24 more HP by level 12"), (8, "Ability Improvement", "Dexterity +2"), (12, "Mobile", "+3 m movement, and leaving melee is free after an attack")],
        picks: &[(2, &["Archery", "Longstrider"]), (11, &["Bear Heart"])],
        gear: &[
            (1, &[
                ("Emerald Ring", "+3 m movement, all the time"),
                ("Haste Helm", "more movement for the first three turns"),
                ("Amulet of Misty Step", "out of a surface, or off a ledge, without touching it"),
            ]),
            (2, &[
                ("Ring of Free Action", "grease, mud and webs don't slow, and no paralysis"),
                ("Cloak of Protection", "+1 AC and saves"),
            ]),
            (3, &[
                ("Gontr Mael", "+3, and it can cast Celestial Haste"),
                ("Armour of Agility", "all of Dexterity counts for AC, and +2 on every save"),
                ("Boots of Persistence", "+3 m movement, nothing slows it, no paralysis, +1 Dexterity saves"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Amulet of Greater Health", "Constitution 23: the most HP one item gives, and advantage on those saves"),
            ]),
        ],
        style: None,
        play: &[
            "He only joins in act 3, so respec him to this right away",
            "Land's Stride: rough ground stops slowing him at Ranger 8",
            "Rage works with a bow. It halves what he takes, and it only ends if he neither attacks nor gets hit",
            "Dread Ambusher gives 3 m more on the first turn. Use it to get off the bad floor",
        ],
    },
    Build {
        who: "Astarion, comfort",
        title: "Bard who opens doors and vanishes",
        pitch: "Hard to kill, rarely misses, and locks just open. Greater Invisibility twice a day. Damage comes last.",
        scores: [8, 16, 16, 8, 12, 14],
        steps: &[("Rogue", "Assassin", 1), ("Bard", "College of Swords", 8), ("Rogue", "Assassin", 2), ("Fighter", "", 1)],
        feats: &[(5, "Lucky", "Three times a day, roll again. Works on attacks, saves and locks"), (9, "Tough", "24 more HP by level 12")],
        picks: &[(2, &["Healing Word", "Longstrider"]), (4, &["Slashing Flourish (Ranged)", "Shatter"]), (5, &["Knock"]), (6, &["Glyph of Warding"]), (7, &["Hypnotic Pattern"]), (8, &["Greater Invisibility"]), (9, &["Dimension Door"]), (12, &["Archery"])],
        gear: &[
            (1, &[
                ("The Graceful Cloth", "for locks and pockets: advantage on the roll. Swap back after"),
                ("Smuggler's Ring", "for locks and pockets: +2 Sleight of Hand"),
                ("Disintegrating Night Walkers", "no webs, no slipping, and a teleport"),
            ]),
            (2, &[("Cloak of Protection", "+1 AC and saves")]),
            (3, &[
                ("The Dead Shot", "proficiency counts twice to hit, which is why he rarely misses"),
                ("Armour of Agility", "all his Dexterity counts, and +2 on every save"),
                ("Cloak of Displacement", "enemies have disadvantage on him until something hurts him. Comes back every turn"),
                ("Mask of Soul Perception", "+2 to hit, and he acts earlier"),
                ("Knock Knuckle Gloves", "for locks: +1 Sleight of Hand, and they cast Knock"),
                ("Stillmaker", "Hold Person, just for holding it"),
            ]),
        ],
        style: None,
        play: &[
            "Turn one: shoot from stealth before they act, so Assassin gives the action back. Then Greater Invisibility, or another shot",
            "Greater Invisibility: enemies have disadvantage on him, he has advantage on them. Two per long rest",
            "In trouble? Dimension Door takes him and one friend out. The boots teleport him for a bonus action",
            "Defensive Flourish gives AC. Use it when enemies are close",
            "Big group: Hypnotic Pattern first, then Glyph of Warding or Shatter. Your own people get hit too",
            "Locks and pockets: cloth, ring and gloves on, Guidance from a friend, then swap back",
            "Save Lucky for a bad save or a lock you can't fail",
            "Expertise: Sleight of Hand and Stealth from Rogue, Persuasion and Perception from Bard",
        ],
    },
    Build {
        who: "Lae'zel, comfort",
        title: "War cleric who won't fall over",
        pitch: "Lots of HP, heals, and a storm around her that hurts and slows everyone close. Steady hits instead of big ones.",
        scores: [17, 8, 16, 10, 14, 8],
        steps: &[("Fighter", "Battle Master", 5), ("Cleric", "War Domain", 5), ("Fighter", "Battle Master", 2)],
        feats: &[(4, "Tough", "24 more HP by level 12"), (9, "Ability Improvement", "Strength +2"), (11, "Lucky", "Three times a day, roll again. Save them for saves and natural 1s")],
        picks: &[(1, &["Defence"]), (3, &["Precision Attack", "Rally", "Evasive Footwork"]), (6, &["Guidance", "Bless", "Healing Word"]), (8, &["Aid"]), (10, &["Spirit Guardians"]), (12, &["Trip Attack", "Riposte"])],
        gear: &[
            (1, &[
                ("Silver Sword of the Astral Plane", "she can't be charmed, and gets advantage on Intelligence, Wisdom and Charisma saves"),
                ("Gloves of Dexterity", "Dexterity 18, so hers can stay at 8. Get them early or she's slow to act"),
                ("Grymskull Helm", "no crits on her, half fire damage"),
            ]),
            (2, &[("Reaper's Embrace", "every hit on her does 2 less")]),
            (3, &[
                ("Amulet of Greater Health", "a lot of HP, and she rarely loses Spirit Guardians"),
                ("Helm of Balduran", "+1 AC and saves, no crits, no stuns, heals 2 a turn"),
                ("Helldusk Boots", "can't be shoved, and she can turn a failed save into a success"),
                ("Armour of Persistence", "resistance and Blade Ward, on top of 2 less from every hit"),
            ]),
        ],
        style: None,
        play: &[
            "Cast Spirit Guardians just before the fight, then walk in. Enemies near her get hurt every turn and move at half speed. Friends are safe",
            "Small fight? Bless instead: +1d4 to hit and on saves for three people. She can only hold one of the two",
            "Aid every morning: more HP for three people until the next long rest",
            "Just missed? Precision Attack adds a die. Guided Strike adds 10",
            "Surrounded? Evasive Footwork gives melee attacks on her disadvantage for a round",
            "Action Surge is an extra action, back after a short rest",
            "Guidance on whoever picks the lock or does the talking",
            "No Great Weapon Master and no Risky Ring: hitting and saving matter more than big numbers here",
        ],
    },
];

/// What's wrong with the damage plan, and what the balanced one does about it.
// my own list wouldn't fit in 80 columns
pub const CONS: &[(&str, &[(&str, &str)])] = &[
    ("Lae'zel", &[
        ("Every save is rolled twice and the worse one counts", "No Risky Ring. Indomitable rerolls a failed save instead"),
        ("9 m of movement for someone who has to touch her targets", "Emerald Ring: 12 m"),
        ("Crits go through once the adamantine armour is gone", "Helm of Balduran"),
        ("No feat goes into staying alive", "Tough, which is 24 HP"),
    ]),
    ("Astarion", &[
        ("Nobody picks locks or disarms traps in the first levels", "Rogue is the first level, with expertise in two skills"),
        ("Three of his shots only come back with a long rest", "Every fight is the same after a short rest"),
        ("Only two feats, and few HP", "Three feats, and one of them is Tough"),
        ("Bad saves, from the Risky Ring", "No ring"),
    ]),
    ("Karlach", &[
        ("Three classes leave her with two feats", "Two classes, three feats"),
        ("One charm or fear spell and she's out of the fight", "Berserker 6: can't be charmed or frightened while raging"),
        ("Slips on ice like anyone else", "Helldusk Boots"),
        ("Nothing stops a crit", "Helm of Balduran"),
    ]),
    ("Minthara", &[
        ("Only two feats, and the second one comes at level 12", "Three feats, and Charisma goes up at level 8"),
        ("Fewer HP than anyone else in the front row", "Tough"),
        ("The Risky Ring eats what her aura gives", "No ring, and Charisma 19 in the aura"),
        ("Good for herself, not for the party", "Aura of Warding: everyone near her takes half damage from spells"),
    ]),
    ("Wyll", &[
        ("Persuasion and Deception need skill picks he may not have", "Beguiling Influence gives both"),
        ("Runs on sorcery points, then he's empty until a long rest", "Warlock slots come back on a short rest"),
        ("Falls over when something reaches him", "Temporary HP every turn from the robe, and for every kill from Dark One's Blessing"),
        ("Bad saves, from the Risky Ring", "No ring"),
    ]),
    ("Shadowheart", &[
        ("Everything hangs on one concentration spell", "Proficiency in Constitution saves from level 4"),
        ("99 HP in the middle of a crowd", "Tough"),
        ("Has to walk into enemies, but walks 9 m", "Emerald Ring"),
        ("Only thinks about orbs", "Death Ward, Freedom of Movement and Aid are prepared"),
    ]),
    ("Gale", &[
        ("The fewest HP in the party", "Tough, and Arcane Ward on top"),
        ("Loses Haste to the first arrow, which stuns his friend", "Proficiency in Constitution saves from level 4, and a robe that adds Intelligence"),
        ("One patch of ice and he's lying down", "Night Walkers"),
        ("No answer when he's surrounded", "Misty Step from the boots, without a slot"),
    ]),
    ("Halsin", &[
        ("The spell he cast before changing drops on the first hit", "Resilient at level 4 instead of 12"),
        ("A weak caster between two shapes", "Wisdom and spells first, brawling second"),
        ("Slow until he's a beast", "Emerald Ring, later Boots of Persistence"),
        ("When the last shape is gone, 99 HP are left", "Tough"),
    ]),
    ("Jaheira", &[
        ("Without wet enemies she's half a caster", "Ice Storm, Spike Growth and healing are prepared too"),
        ("Call Lightning needs concentration, and she isn't trained in it", "A Fighter's first level gives Constitution saves"),
        ("Slips more often than not", "Ketheric's Shield and Armour of Agility"),
        ("Slow, and has to stay close", "Mobile and the Emerald Ring"),
    ]),
    ("Minsc", &[
        ("Everything happens on turn one", "Dread Ambusher needs no stealth, and flourishes work on any turn"),
        ("The bonus shots need a long rest", "Nothing here does"),
        ("Bad saves, from the Risky Ring", "No ring, and he's trained in Dexterity saves"),
        ("9 m of movement, and few HP", "Emerald Ring, Boots of Persistence and Tough"),
    ]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Class;

    #[test]
    fn plans_add_up() {
        for b in BUILDS {
            assert_eq!(b.steps.iter().map(|s| s.2).sum::<u32>(), 12, "{}", b.who);
            // 27 points: 8 is free, 15 costs 9, then +2 and +1 on two of them
            let cost = |s: i32| if s > 13 { 5 + (s - 13) * 2 } else { s - 8 };
            let fits = (0..6).flat_map(|a| (0..6).map(move |c| (a, c))).filter(|(a, c)| a != c).any(|(a, c)| {
                let mut s = b.scores;
                s[a] -= 2;
                s[c] -= 1;
                s.iter().all(|x| (8..=15).contains(x)) && s.iter().map(|x| cost(*x)).sum::<i32>() == 27
            });
            assert!(fits, "{} isn't a 27 point buy", b.who);
        }
    }

    /// Everything a plan names has to exist, at the level or act it says.
    #[test]
    fn plans_match_the_game() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let db = Db::load(path).unwrap();
        let p = crate::places::load(path, &db.common, &db.normal).unwrap().0;
        let r = &db.normal;
        let mut wrong = vec![];
        for b in BUILDS {
            let mut feat_levels = vec![];
            for level in 1..=12 {
                let (class, sub, n) = b.step(level).unwrap();
                let Some(c) = db.classes.iter().find(|c| c.name == class) else {
                    wrong.push(format!("{}: no class {class}", b.who));
                    continue;
                };
                if !sub.is_empty() && !c.subclasses.iter().any(|s| s.name == sub) {
                    wrong.push(format!("{}: no subclass {sub}", b.who));
                }
                if c.levels.iter().any(|l| l.level == n && l.feat) {
                    feat_levels.push(level);
                }
            }
            let feats: Vec<u32> = b.feats.iter().map(|f| f.0).collect();
            if feats != feat_levels {
                wrong.push(format!("{}: feats at {feats:?}, the game gives them at {feat_levels:?}", b.who));
            }
            for (_, f, _) in b.feats {
                if !db.feats.iter().any(|x| x.name == *f) {
                    wrong.push(format!("{}: no feat {f}", b.who));
                }
            }
            for (level, names) in b.picks {
                for name in *names {
                    let ok = (1..=*level).filter_map(|l| b.step(l)).any(|(class, sub, n)| {
                        let c = db.classes.iter().find(|c| c.name == class).unwrap();
                        let s = c.subclasses.iter().find(|s| s.name == sub);
                        let has = |c: &Class| {
                            c.levels.iter().filter(|l| l.level <= n).any(|l| {
                                l.passives.iter().chain(l.picks.iter().flat_map(|p| &p.1)).any(|id| {
                                    r.spell_at.get(id).is_some_and(|i| r.spells[*i].name == *name) || db.passive(r, id).is_some_and(|p| p.name == *name)
                                })
                            })
                        };
                        has(c) || s.is_some_and(has)
                    });
                    if !ok {
                        wrong.push(format!("{}: can't have {name} at level {level}", b.who));
                    }
                }
            }
            for (act, names) in b.gear {
                for (name, _) in *names {
                    let found: Vec<_> = r.items.iter().filter(|i| i.name == *name && !i.spare).collect();
                    match found[..] {
                        [] => wrong.push(format!("{}: no item {name}", b.who)),
                        ref all if !all.iter().any(|i| minmax::first(&p, i).is_some_and(|f| f.0 == *act)) => {
                            wrong.push(format!("{}: {name} isn't from act {act}: {:?}", b.who, all.iter().map(|i| minmax::first(&p, i).map(|f| f.0)).collect::<Vec<_>>()))
                        }
                        _ => {}
                    }
                }
            }
            if let Some(style) = b.style.filter(|_| !b.balanced()) {
                let s = b.split(12);
                let fx = b.bonus(&db, 3);
                let best = minmax::weapons(&db, &p, &s, style, b.who, b.score(), 17, 3, &fx).first().map(|x| x.0);
                let whole = fx + best.map(|i| effects(&db, i, style, b.who)).unwrap_or_default();
                let all = minmax::splits(style, best, b.score(), 17, &whole);
                // nothing left out that would help much more than what's worn there
                // Minsc only joins in act 3
                for act in (if b.who == "Minsc" { 3 } else { 1 })..=3 {
                    let on = b.wear(&db, act);
                    let arm = minmax::weapons(&db, &p, &s, style, b.who, b.score(), 17, act, &b.bonus(&db, act)).first().map(|x| x.0);
                    let sum = |on: &[&Item]| on.iter().map(|i| effects(&db, i, style, b.who)).chain(arm.map(|i| effects(&db, i, style, b.who))).fold(Fx::default(), |a, b| a + b);
                    let now = minmax::damage(&s, style, arm, b.score(), 17, &sum(&on)).unwrap().fight();
                    println!("  act {act}: {now:.0} with {} and {}", arm.map_or("nothing", |i| &i.name), on.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(", "));
                    for (i, _) in minmax::gear(&db, &p, &s, style, b.who, arm, b.score(), 17, act, &Fx::default()) {
                        let spot = slot(i).unwrap().0;
                        if spot == "Armour" {
                            continue; // worn to not die
                        }
                        for k in (0..on.len()).filter(|k| slot(on[*k]).unwrap().0 == spot).map(Some).chain([None]) {
                            if k.is_none() && on.iter().filter(|o| slot(o).unwrap().0 == spot).count() >= slot(i).unwrap().1 {
                                continue;
                            }
                            let mut other: Vec<&Item> = on.iter().enumerate().filter(|(n, o)| Some(*n) != k && o.id != i.id).map(|x| *x.1).collect();
                            other.push(i);
                            let then = minmax::damage(&s, style, arm, b.score(), 17, &sum(&other)).unwrap().fight();
                            if then > now * 1.02 {
                                println!("    {} instead of {}: {then:.0}", i.name, k.map_or("nothing", |k| &on[k].name));
                            }
                            if then > now * 1.05 {
                                wrong.push(format!("{} act {act}: {} instead of {} does {then:.0}, not {now:.0}", b.who, i.name, k.map_or("nothing", |k| &on[k].name)));
                            }
                        }
                    }
                }
                let mine = all.iter().find(|x| x.0 == s).map(|x| x.1.fight()).unwrap_or(0.0);
                println!("{}: {} does {mine:.0}, best is {} with {:.0}", b.who, minmax::name(&s), minmax::name(&all[0].0), all[0].1.fight());
                // the best rested, or the best over a day of rested and later fights
                let day = |d: &minmax::Damage| d.fight() + d.later();
                let my = all.iter().find(|x| x.0 == s).map_or(0.0, |x| day(&x.1));
                if mine < all[0].1.fight() * 0.95 && my < all.iter().map(|x| day(&x.1)).fold(0.0, f64::max) * 0.95 {
                    wrong.push(format!("{}: {} beats this plan", b.who, minmax::name(&all[0].0)));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
