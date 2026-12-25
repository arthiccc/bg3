//! One plan for each companion. The class splits come out of `minmax`, the rest
//! is checked against the game's files by the test at the bottom.

use crate::minmax::{CLASSES, Split, Style};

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
    /// (act, items)
    pub gear: &'static [(u32, &'static [&'static str])],
    pub style: Option<Style>,
    /// classes the splits are compared over, and what has to stay
    pub against: &'static [&'static str],
    pub keep: (&'static str, u32),
    pub play: &'static [&'static str],
}

impl Build {
    /// Class levels once the character is `level`.
    pub fn split(&self, level: u32) -> Split {
        let (mut s, mut left) = ([0; 7], level);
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
    /// The score attacks use.
    pub fn score(&self) -> i32 {
        match self.style {
            Some(Style::Bow) => self.scores[1],
            Some(Style::Blast) => self.scores[5],
            _ => self.scores[0],
        }
    }
}

// Withers takes 100 gold per respec and has never once asked if you're okay
pub const BUILDS: &[Build] = &[
    Build {
        who: "Lae'zel",
        title: "Battle Master with a last Barbarian level",
        pitch: "Three heavy swings an action, six with Action Surge, all at +10 damage. The last level adds Rage on top.",
        scores: [17, 14, 16, 8, 10, 8],
        steps: &[("Fighter", "Battle Master", 11), ("Barbarian", "", 1)],
        feats: &[(4, "Great Weapon Master", "Turn its -5 to hit, +10 damage on"), (6, "Ability Improvement", "Strength +2"), (8, "Ability Improvement", "Strength +1, Wisdom +1")],
        picks: &[(1, &["Great Weapon Fighting"]), (3, &["Precision Attack", "Trip Attack", "Riposte"]), (7, &["Menacing Attack", "Pushing Attack"])],
        gear: &[
            (1, &["Haste Helm", "Adamantine Scale Mail", "Gloves of the Growling Underdog", "Caustic Band", "Broodmother's Revenge"]),
            (2, &["Killer's Sweetheart", "Risky Ring"]),
            (3, &["Helm of Balduran", "Armour of Agility", "Helldusk Gloves", "Helldusk Boots"]),
        ],
        style: Some(Style::TwoHanded),
        against: &["Fighter", "Barbarian", "Paladin", "Rogue"],
        keep: ("Fighter", 5),
        play: &[
            "The Silver Sword is on Voss at the Mountain Pass. Don't fight him for it: make him drop it with Command or a disarm, grab it and leave",
            "Precision Attack only when an all-in swing would just miss",
            "Trip first: everyone in melee then attacks with advantage",
            "Action Surge on turn one, on the most dangerous target",
            "Rage doesn't work in heavy armour, so stay in medium armour if you take level 12 as Barbarian. In heavy armour, take Fighter 12 instead",
        ],
    },
    Build {
        who: "Astarion",
        title: "Assassin archer",
        pitch: "Starts from stealth, shoots, gets the action back, then Action Surges. Most fights lose an enemy before they begin.",
        scores: [8, 17, 16, 8, 14, 10],
        steps: &[("Fighter", "Battle Master", 5), ("Rogue", "Assassin", 4), ("Fighter", "Battle Master", 2), ("Rogue", "Assassin", 1)],
        feats: &[(4, "Sharpshooter", "Turn its -5 to hit, +10 damage on"), (9, "Ability Improvement", "Dexterity +2"), (10, "Ability Improvement", "Dexterity +1, Constitution +1")],
        picks: &[(1, &["Archery"]), (3, &["Precision Attack", "Trip Attack", "Menacing Attack"]), (11, &["Pushing Attack", "Disarming Attack"])],
        gear: &[
            (1, &["Gloves of Archery", "Haste Helm", "Caustic Band", "Broodmother's Revenge", "Club of Hill Giant Strength"]),
            (2, &["Risky Ring", "Killer's Sweetheart", "Yuan-ti Scale Mail"]),
            (3, &["Armour of Agility", "Helldusk Helmet", "Helldusk Boots"]),
        ],
        style: Some(Style::Bow),
        against: &["Fighter", "Rogue", "Ranger"],
        keep: ("Rogue", 3),
        play: &[
            "Fighter comes first because Extra Attack at level 5 is worth more than any Rogue level. Someone else picks the locks until level 6",
            "Hide, then open the fight with a shot. The Assassin bonuses only work before enemies have had a turn",
            "Trigger Sneak Attack once a turn. An ally next to the target is enough",
            "High ground gives +2 to hit, which pays back part of Sharpshooter's -5",
            "Titanstring Bow adds your Strength modifier, so it's far better with Club of Hill Giant Strength in the melee slot or a strength elixir",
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
            (1, &["Ring of Flinging", "Gloves of Uninhibited Kushigo", "Haste Helm", "Caustic Band"]),
            (2, &["Enraging Heart Garb"]),
            (3, &["Bonespike Garb", "Bonespike Helmet", "Bonespike Boots"]),
        ],
        style: Some(Style::Throw),
        against: &["Barbarian", "Rogue", "Fighter"],
        keep: ("Barbarian", 5),
        play: &[
            "Frenzy on turn one, then throw with your action",
            "Frenzied Throw uses the bonus action and knocks the target prone. Thief gives a second one",
            "Drink a strength elixir every long rest, it raises hit chance and damage twice over",
            "Dwarven Thrower's extra damage only works for dwarves",
        ],
    },
    Build {
        who: "Minthara",
        title: "Vengeance smiter",
        pitch: "Every hit carries a Divine Smite. Fighter adds Action Surge and superiority dice, Sorcerer adds spell slots.",
        scores: [16, 10, 14, 8, 8, 17],
        steps: &[("Paladin", "Oath of Vengeance", 6), ("Fighter", "Battle Master", 4), ("Sorcerer", "Shadow Magic", 2)],
        feats: &[(4, "Great Weapon Master", "Turn its -5 to hit, +10 damage on"), (10, "Ability Improvement", "Strength +2")],
        picks: &[(2, &["Great Weapon Fighting"]), (7, &["Defence"]), (9, &["Precision Attack", "Trip Attack", "Menacing Attack"]), (11, &["Shield", "Magic Missile"])],
        gear: &[
            (1, &["Adamantine Splint Armour", "Haste Helm", "Gloves of the Growling Underdog", "Caustic Band"]),
            (2, &["Killer's Sweetheart", "Risky Ring"]),
            (3, &["Helm of Balduran", "Helldusk Gloves", "Helldusk Boots", "Cloak of The Weave"]),
        ],
        style: Some(Style::TwoHanded),
        against: &["Paladin", "Sorcerer", "Fighter"],
        keep: ("Paladin", 6),
        play: &[
            "Set Divine Smite to ask on a hit, and spend slots on crits first: a crit doubles the smite dice",
            "Paladin 6 gives nearby allies your Charisma bonus on saving throws",
            "Vow of Enmity gives advantage, which pays back Great Weapon Master's -5",
            "Paladin 6 / Sorcerer 6 does less in one fight, but has far more slots for a long day and gets Haste",
        ],
    },
    Build {
        who: "Wyll",
        title: "Sorlock",
        pitch: "Eldritch Blast twice a turn. Each beam adds Charisma, and every bonus from gear counts per beam.",
        scores: [8, 14, 16, 8, 10, 17],
        steps: &[("Warlock", "The Fiend", 2), ("Sorcerer", "Draconic Bloodline", 10)],
        feats: &[(6, "Ability Improvement", "Charisma +2"), (10, "Ability Improvement", "Charisma +1, Constitution +1")],
        picks: &[(1, &["Eldritch Blast", "Hex"]), (2, &["Agonising Blast", "Repelling Blast"]), (3, &["Shield"]), (5, &["Metamagic: Quickened Spell"]), (7, &["Counterspell", "Haste"])],
        gear: &[
            (1, &["The Spellsparkler", "Haste Helm"]),
            (2, &["Potent Robe", "Callous Glow Ring", "Coruscation Ring"]),
            (3, &["Markoheshkir", "Birthright", "Cloak of The Weave", "Rhapsody", "Spellmight Gloves"]),
        ],
        style: Some(Style::Blast),
        against: &["Warlock", "Sorcerer", "Fighter"],
        keep: ("Warlock", 2),
        play: &[
            "Hex the target, blast, then blast again with Quickened Spell",
            "Repelling Blast pushes enemies off ledges, which skips their HP entirely",
            "Turn spare spell slots into sorcery points between fights",
            "Potent Robe adds Charisma to cantrip damage again. It's the biggest single upgrade",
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
            (1, &["Blood of Lathander", "Phalar Aluve", "Luminous Armour", "Holy Lance Helm", "Adamantine Shield", "The Whispering Promise"]),
            (2, &["Callous Glow Ring", "Coruscation Ring"]),
            (3, &["Amulet of The Devout", "The Reviving Hands"]),
        ],
        style: None,
        against: &[],
        keep: ("", 0),
        play: &[
            "Spirit Guardians on turn one, set to radiant, then walk through as many enemies as you can",
            "Outside of that: Bless on your three best attackers",
            "Use Warding Flare on the attack that would hurt most",
            "Aid at the highest slot after every long rest, it lasts all day",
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
            (1, &["Melf's First Staff", "Psychic Spark", "Necklace of Elemental Augmentation"]),
            (2, &["Ne'er Misser", "Callous Glow Ring"]),
            (3, &["Markoheshkir", "Hood of the Weave", "Cloak of The Weave", "Spellmight Gloves"]),
        ],
        style: None,
        against: &[],
        keep: ("", 0),
        play: &[
            "Drop Fireball on your own melee. Sculpt Spells keeps them safe",
            "From level 10, Empowered Evocation adds Intelligence to evocation damage",
            "Make enemies wet first, then lightning or cold does double damage",
            "Learn every scroll you find. Keep Counterspell ready for bosses",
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
        gear: &[(1, &["Shapeshifter's Boon Ring", "Broodmother's Revenge"]), (3, &["Armour of Moonbasking", "Shapeshifter Hat", "Cloak of The Weave"])],
        style: None,
        against: &[],
        keep: ("", 0),
        play: &[
            "Cast a concentration spell first, then change shape. It keeps going",
            "Owlbear from level 6, and Myrmidons from level 10. Tavern Brawler only counts for the Earth one",
            "Losing a form only costs the form, so stand in front",
            "Heroes' Feast after every long rest from level 11",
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
        gear: &[(2, &["Yuan-ti Scale Mail"]), (3, &["Markoheshkir", "Hood of the Weave", "Cloak of The Weave", "Amulet of The Devout"])],
        style: None,
        against: &[],
        keep: ("", 0),
        play: &[
            "Rain first: wet enemies take double lightning and cold damage",
            "Call Lightning again every turn without spending another slot",
            "Spike Growth on a doorway, then push or pull enemies across it",
        ],
    },
    Build {
        who: "Minsc",
        title: "Gloom Stalker assassin",
        pitch: "Still a Ranger, with the strongest first turn of any archer: an extra shot, the action back, and Action Surge.",
        scores: [8, 17, 16, 8, 14, 10],
        steps: &[("Ranger", "Gloom Stalker", 5), ("Rogue", "Assassin", 4), ("Fighter", "Battle Master", 3)],
        feats: &[(4, "Sharpshooter", "Turn its -5 to hit, +10 damage on"), (9, "Ability Improvement", "Dexterity +2")],
        picks: &[(2, &["Archery", "Hunter's Mark"]), (12, &["Precision Attack", "Trip Attack", "Menacing Attack"])],
        gear: &[(1, &["Gloves of Archery", "Haste Helm", "Caustic Band"]), (2, &["Risky Ring", "Killer's Sweetheart"]), (3, &["Armour of Agility", "Helldusk Helmet", "Helldusk Boots"])],
        style: Some(Style::Bow),
        against: &["Fighter", "Rogue", "Ranger"],
        keep: ("Ranger", 5),
        play: &[
            "He joins in act 3, so respec him straight to the end state",
            "Hide, then open with Dread Ambusher's extra shot",
            "Spend everything on turn one. He's an average archer after it",
            "Astarion's plan does more over a long fight. This one kills faster",
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Class, Db};
    use crate::minmax;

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
                for name in *names {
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
            if let Some(style) = b.style {
                let s = b.split(12);
                let best = minmax::weapons(&db, &p, &s, style, b.score(), 17, 3).first().map(|x| x.0);
                let all = minmax::splits(b.against, b.keep, style, best, b.score(), 17);
                let mine = all.iter().find(|x| x.0 == s).map(|x| x.1.fight()).unwrap_or(0.0);
                println!("{}: {} does {mine:.0}, best is {} with {:.0}", b.who, minmax::name(&s), minmax::name(&all[0].0), all[0].1.fight());
                if mine < all[0].1.fight() * 0.97 {
                    wrong.push(format!("{}: {} beats this plan", b.who, minmax::name(&all[0].0)));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
