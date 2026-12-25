//! Works out damage from class levels and weapons, to compare class splits and
//! gear. The rules are the game files' own: Extra Attack at 5 and 11, Great
//! Weapon Master and Sharpshooter at -5 to hit and +10 damage, and so on.

use crate::calc::{Edge, chances, halves, per_attack};
use crate::db::{Db, Item, Rarity, Spell};
use crate::places::{How, Place, Places};
use crate::text;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    TwoHanded,
    Bow,
    Throw,
    Blast,
}

pub const CLASSES: [&str; 7] = ["Fighter", "Barbarian", "Ranger", "Rogue", "Paladin", "Sorcerer", "Warlock"];

/// Levels in each of CLASSES.
pub type Split = [u32; 7];

const FEATS: [&[u32]; 7] = [&[4, 6, 8, 12], &[4, 8, 12], &[4, 8, 12], &[4, 8, 10, 12], &[4, 8, 12], &[4, 8, 12], &[4, 8, 12]];

pub fn feats(s: &Split) -> usize {
    s.iter().zip(FEATS).map(|(n, at)| at.iter().filter(|a| *a <= n).count()).sum()
}

#[derive(Clone, Copy, Debug)]
pub struct Damage {
    /// the first turn, with everything that only works then
    pub opening: f64,
    pub turn: f64,
}

impl Damage {
    /// Three turns, about how long a fight lasts.
    pub fn fight(&self) -> f64 {
        self.opening + 2.0 * self.turn
    }
}

/// Dice average, flat bonus and enchantment of a weapon in the way this style uses it.
fn weapon(i: &Item) -> Option<(f64, f64, i32)> {
    let w = i.weapon.as_ref()?;
    let (mut dice, mut flat) = halves(&w.damage)?;
    for (d, _) in &w.extra {
        // "Strength Modifier" and such can't be counted without a character
        if let Some((a, b)) = halves(d) {
            (dice, flat) = (dice + a, flat + b);
        }
    }
    Some((dice, flat, w.enchantment))
}

pub fn damage(s: &Split, style: Style, item: Option<&Item>, score: i32, ac: i32) -> Option<Damage> {
    let [fighter, barbarian, ranger, rogue, paladin, sorcerer, warlock] = *s;
    let level: u32 = s.iter().sum();
    let count = feats(s) as i32;
    // the feat that makes the style work comes first, then the ability up to 20
    let first = (style != Style::Blast) as i32;
    let ability = ((score + 2 * (count - first).max(0)).min(20) - 10).div_euclid(2);
    let proficiency = 2 + (level as i32 - 1) / 4;

    if style == Style::Blast {
        if warlock < 2 {
            return None;
        }
        let beams = if level >= 10 { 3.0 } else if level >= 5 { 2.0 } else { 1.0 };
        let (hit, crit) = chances(ability + proficiency, ac, 20, Edge::None);
        let cast = beams * per_attack(5.5, ability as f64, hit, crit);
        // Quickened Spell: a second blast for 3 sorcery points, once a turn while they last
        let quick = if sorcerer >= 3 { (sorcerer / 3).min(3) as f64 } else { 0.0 };
        let surge = if fighter >= 2 { cast } else { 0.0 };
        return Some(Damage { opening: cast + surge + quick.min(1.0) * cast, turn: cast + (quick - 1.0).max(0.0) / 2.0 * cast });
    }

    let (dice, flat, enchantment) = weapon(item?)?;
    let set = if fighter >= 11 { 3.0 } else if [fighter, barbarian, ranger, paladin].iter().any(|n| *n >= 5) { 2.0 } else { 1.0 };
    let mut hit = ability + proficiency + enchantment;
    let mut plus = flat + (ability + enchantment) as f64;
    if style == Style::Bow && (ranger >= 2 || fighter >= 1) {
        hit += 2; // Archery
    }
    if style != Style::Bow && barbarian >= 1 {
        plus += if barbarian >= 9 { 3.0 } else { 2.0 }; // Rage
    }
    if style == Style::Throw && count > 0 {
        hit += ability; // Tavern Brawler
        plus += ability as f64;
    }
    let one = |hit: i32, plus: f64| {
        let (h, c) = chances(hit, ac, 20, Edge::None);
        (per_attack(dice, plus, h, c), h, c)
    };
    let mut each = one(hit, plus);
    if style != Style::Throw && count > 0 {
        let all_in = one(hit - 5, plus + 10.0);
        if all_in.0 > each.0 {
            each = all_in;
        }
    }
    let (each, h, c) = each;
    // Berserker's bonus action attack or throw, and Thief's second one
    let bonus = if barbarian >= 3 && style != Style::Bow { 1.0 + (rogue >= 3) as u32 as f64 } else { 0.0 };
    // once a turn, if any of the turn's attacks hit
    let sneak = |attacks: f64| if style == Style::Bow { rogue.div_ceil(2) as f64 * 3.5 * (1.0 - (1.0 - h).powf(attacks) + c) } else { 0.0 };
    // superiority dice, spread over the fight
    let count = if fighter >= 7 { 5.0 } else { 4.0 };
    let die = if fighter >= 10 { 5.5 } else { 4.5 };
    let maneuvers = if fighter >= 3 { count * die / 3.0 } else { 0.0 };

    let smites = if paladin >= 2 && style == Style::TwoHanded { smite((sorcerer + paladin / 2) as usize, (3.0 * (set + bonus) * h).round() as usize) * (1.0 + c / h) / 3.0 } else { 0.0 };

    let turn = (set + bonus) * each + sneak(set) + maneuvers + smites;
    let mut opening = turn;
    if fighter >= 2 {
        opening += set * each; // Action Surge
    }
    if ranger >= 3 && style == Style::Bow {
        opening += each + 4.5 * h; // Dread Ambusher: one more attack, with 1d8
    }
    if rogue >= 3 && style == Style::Bow {
        opening += set * each; // Assassin's Alacrity gives the action back
    }
    Some(Damage { opening, turn })
}

/// Divine Smite with the `hits` best spell slots a caster of this level has: 2d8,
/// and 1d8 more for each slot level up to 5d8.
// slots go in, god comes out
fn smite(caster: usize, hits: usize) -> f64 {
    const SLOTS: [[usize; 6]; 13] = [
        [0; 6],
        [2, 0, 0, 0, 0, 0],
        [3, 0, 0, 0, 0, 0],
        [4, 2, 0, 0, 0, 0],
        [4, 3, 0, 0, 0, 0],
        [4, 3, 2, 0, 0, 0],
        [4, 3, 3, 0, 0, 0],
        [4, 3, 3, 1, 0, 0],
        [4, 3, 3, 2, 0, 0],
        [4, 3, 3, 3, 1, 0],
        [4, 3, 3, 3, 2, 0],
        [4, 3, 3, 3, 2, 1],
        [4, 3, 3, 3, 2, 1],
    ];
    let all = SLOTS[caster.min(12)].iter().enumerate().flat_map(|(l, n)| std::iter::repeat_n((l + 2).min(5) as f64 * 4.5, *n));
    let mut all: Vec<f64> = all.collect();
    all.reverse();
    all.iter().take(hits).sum()
}

/// Whether a thrown weapon says it comes back.
fn returns(db: &Db, i: &Item) -> bool {
    i.boosts.iter().any(|b| b.contains("Item Return")) || i.passives.iter().filter_map(|p| db.passive(&db.normal, p)).any(|p| p.text.contains("return"))
}

pub fn fits(i: &Item, style: Style) -> bool {
    let Some(w) = &i.weapon else { return false };
    let has = |p: &str| i.properties.iter().any(|x| x == p);
    match style {
        Style::TwoHanded => !w.ranged && has("Twohanded"),
        Style::Bow => w.ranged && has("Twohanded"),
        Style::Throw => has("Thrown"),
        Style::Blast => false,
    }
}

/// 1 to 3, or None for places that come too late or aren't tied to an act.
pub fn act(p: &Place) -> Option<u32> {
    // seen in act 2, but only fought in act 3
    if p.who.contains("Gortash") {
        return Some(3);
    }
    match p.act {
        "Prologue" | "Act 1" => Some(1),
        "Act 2" | "Between act 2 and 3" => Some(2),
        "Act 3" => Some(3),
        _ => None,
    }
}

/// The earliest act an item can be had in for sure, and where.
pub fn first<'a>(p: &'a Places, i: &Item) -> Option<(u32, &'a Place)> {
    let late = |x: &Place| matches!(x.how, How::Table | How::Script) as u32;
    p.sure(&i.id)
        // plain gear on an enemy's back mostly can't be looted
        .filter(|x| x.how != How::Worn || i.rarity > Rarity::Common)
        .filter_map(|x| Some((act(x)?, x)))
        .min_by_key(|(a, x)| (*a, late(x), x.how))
}

/// Every weapon for the style that can be had by `by`, best average damage first.
pub fn weapons<'a>(db: &'a Db, p: &Places, s: &Split, style: Style, score: i32, ac: i32, by: u32) -> Vec<(&'a Item, Damage)> {
    let mut v: Vec<(&Item, Damage)> = db
        .normal
        .items
        .iter()
        .filter(|i| !i.spare && fits(i, style) && first(p, i).is_some_and(|f| f.0 <= by))
        .filter(|i| style != Style::Throw || returns(db, i))
        .filter_map(|i| Some((i, damage(s, style, Some(i), score, ac)?)))
        .collect();
    v.sort_by(|a, b| b.1.turn.total_cmp(&a.1.turn).then(b.0.rarity.cmp(&a.0.rarity)));
    v
}

/// Every way to spend 12 levels on `from`, best three-turn fight first.
// tries every class split there is, like a wizard at a buffet
pub fn splits(from: &[&str], keep: (&str, u32), style: Style, item: Option<&Item>, score: i32, ac: i32) -> Vec<(Split, Damage)> {
    let at: Vec<usize> = from.iter().filter_map(|c| CLASSES.iter().position(|x| x == c)).collect();
    let keep = (CLASSES.iter().position(|x| *x == keep.0).unwrap_or(0), keep.1);
    let mut all = vec![];
    fn fill(at: &[usize], left: u32, s: Split, out: &mut Vec<Split>) {
        match at {
            [] => {}
            [last] => {
                let mut s = s;
                s[*last] = left;
                out.push(s);
            }
            [one, rest @ ..] => {
                for n in 0..=left {
                    let mut s = s;
                    s[*one] = n;
                    fill(rest, left - n, s, out);
                }
            }
        }
    }
    fill(&at, 12, [0; 7], &mut all);
    let mut v: Vec<(Split, Damage)> = all.into_iter().filter(|s| s[keep.0] >= keep.1).filter_map(|s| Some((s, damage(&s, style, item, score, ac)?))).collect();
    v.sort_by(|a, b| b.1.fight().total_cmp(&a.1.fight()));
    v
}

/// A class's damage spells, by the average of all their dice with the best slot
/// up to `slot`: (spell, slot, damage per target).
pub fn spells<'a>(db: &'a Db, class: &str, sub: &str, slot: u32) -> Vec<(&'a Spell, u32, f64)> {
    let sub = format!("{class} ({sub})");
    let dice = |v: &[String], n: f64| -> f64 {
        // "10d6 + 40 Force": the part before the damage type. Healing isn't damage
        v.iter().filter(|d| !d.contains("hit points")).filter_map(|d| text::average(d.rsplit_once(' ')?.0)).sum::<f64>() * n
    };
    let shots = |t: &str| t.strip_suffix(" projectiles").and_then(|n| n.parse().ok()).unwrap_or(1.0);
    let mut v: Vec<(&Spell, u32, f64)> = db
        .normal
        .spells
        .iter()
        .filter(|s| !s.school.is_empty() && (1..=slot).contains(&s.level) && s.classes.iter().any(|c| c.0 == class || c.0 == sub))
        .filter_map(|s| {
            let base = (s, s.level, dice(&s.damage, shots(&s.targets)));
            let up = s.upcast.iter().filter(|u| u.level <= slot).map(|u| (s, u.level, dice(&u.damage, shots(&u.targets))));
            // the cheapest slot that gives the most
            up.chain([base]).filter(|x| x.2 > 0.0).max_by(|a, b| a.2.total_cmp(&b.2).then(b.1.cmp(&a.1)))
        })
        .collect();
    v.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.name.cmp(&b.0.name)));
    v.dedup_by(|a, b| a.0.name == b.0.name);
    v
}

// "Paladin 6 / Fighter 4 / Sorcerer 2" is not a person, it is a tax arrangement
pub fn name(s: &Split) -> String {
    let mut v: Vec<(u32, &str)> = s.iter().zip(CLASSES).filter(|x| *x.0 > 0).map(|(n, c)| (*n, c)).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.iter().map(|(n, c)| format!("{c} {n}")).collect::<Vec<_>>().join(" / ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blasts() {
        // Warlock 2 / Sorcerer 10, CHA 17: two feats make it 20, +9 to hit
        let d = damage(&[0, 0, 0, 0, 0, 10, 2], Style::Blast, None, 17, 16).unwrap();
        let cast = 3.0 * (0.7 * 10.5 + 0.05 * 5.5);
        assert!((d.opening - 2.0 * cast).abs() < 1e-9 && (d.turn - 2.0 * cast).abs() < 1e-9, "{d:?} {cast}");
        assert_eq!(feats(&[3, 0, 5, 4, 0, 0, 0]), 2);
        assert_eq!(feats(&[12, 0, 0, 0, 0, 0, 0]), 4);
    }

    #[test]
    fn smites() {
        // caster level 9: one level 5 slot and three level 4 ones all give 5d8
        assert_eq!(smite(9, 4), 4.0 * 22.5);
        assert_eq!(smite(1, 5), 2.0 * 9.0);
    }

    #[test]
    fn hardest() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let db = crate::db::Db::load(std::path::Path::new(&path)).unwrap();
        for (c, s) in [("Cleric", "Light Domain"), ("Wizard", "Evocation"), ("Druid", "Circle of the Moon"), ("Druid", "Circle of the Land")] {
            println!("== {c}");
            for (s, slot, d) in spells(&db, c, s, 6).iter().take(12) {
                println!("  act {d:.0} {} slot {slot} {:?} {}", s.name, s.damage, s.targets);
            }
        }
    }

    #[test]
    fn real() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let db = crate::db::Db::load(path).unwrap();
        let p = crate::places::load(path, &db.common, &db.normal).unwrap().0;
        for (who, from, keep, style, score) in [
            ("two-hander", &["Fighter", "Barbarian", "Rogue", "Paladin", "Ranger"][..], ("Fighter", 5), Style::TwoHanded, 17),
            ("bow", &["Fighter", "Ranger", "Rogue"][..], ("Rogue", 3), Style::Bow, 17),
            ("bow minsc", &["Fighter", "Ranger", "Rogue"][..], ("Ranger", 5), Style::Bow, 17),
            ("smite", &["Paladin", "Sorcerer", "Fighter"][..], ("Paladin", 2), Style::TwoHanded, 16),
            ("throw", &["Fighter", "Barbarian", "Rogue"][..], ("Barbarian", 3), Style::Throw, 17),
            ("blast", &["Warlock", "Sorcerer", "Fighter"][..], ("Warlock", 2), Style::Blast, 17),
        ] {
            println!("== {who}");
            let base: Split = [12, 0, 0, 0, 0, 0, 0];
            for a in 1..=3 {
                for (i, d) in weapons(&db, &p, &base, style, score, 17, a).iter().take(5) {
                    let f = first(&p, i).unwrap();
                    println!("  act {a}: {:.1} {} [{}] | {:?} {} {}", d.turn, i.name, i.id, f.1.how, f.1.who, f.1.area);
                }
            }
            let best = weapons(&db, &p, &base, style, score, 17, 3).first().map(|x| x.0);
            for ac in [17] {
                for (s, d) in splits(from, keep, style, best, score, ac).iter().take(6) {
                    println!("  ac {ac}: {:.0} (open {:.0}, turn {:.0}) {}", d.fight(), d.opening, d.turn, name(s));
                }
            }
        }
    }
}
