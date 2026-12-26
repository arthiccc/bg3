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
    /// a hand crossbow in each hand
    Pair,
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

/// What gear adds to every attack. Parts of a point are for things that only
/// work some of the time: "while surrounded" counts for half.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Fx {
    hit: f64,
    flat: f64,
    dice: f64,
    /// how many numbers below 20 also crit
    crit: f64,
    on_crit: f64,
    /// how often there's advantage
    edge: f64,
    /// the ability's modifier again: on a hit, on a miss
    again: f64,
    miss: f64,
    /// proficiency counts once more
    skill: f64,
    sneak: f64,
    /// Spellmight: -5 to hit for 1d8
    gamble: f64,
    /// the ability becomes at least this
    least: i32,
    /// +2, up to a limit
    raise: (i32, i32),
}

impl std::ops::Add for Fx {
    type Output = Fx;
    fn add(self, o: Fx) -> Fx {
        Fx {
            hit: self.hit + o.hit,
            flat: self.flat + o.flat,
            dice: self.dice + o.dice,
            crit: self.crit + o.crit,
            on_crit: self.on_crit + o.on_crit,
            // two sources don't add up
            edge: self.edge.max(o.edge),
            again: self.again + o.again,
            miss: self.miss.max(o.miss),
            skill: self.skill.max(o.skill),
            sneak: self.sneak + o.sneak,
            gamble: self.gamble.max(o.gamble),
            least: self.least.max(o.least),
            raise: if self.raise.0 > o.raise.0 { self.raise } else { o.raise },
        }
    }
}

/// Effects that say when they work, by the name the game gives them.
/// (name, for which attacks, what it adds)
// every one of these was read by hand. there were 634 items. send help
fn effect(name: &str, text: &str, style: Style, who: &str) -> Fx {
    let melee = style == Style::TwoHanded;
    let throw = style == Style::Throw;
    let shot = matches!(style, Style::Bow | Style::Pair);
    let blast = style == Style::Blast;
    let hits = !blast;
    let z = Fx::default();
    match name {
        "Corellon's Guiding Hand" if shot => Fx { flat: 2.0, ..z },
        "Malefic Excretion" if hits => Fx { flat: 2.0, ..z },
        "Callous Glow" => Fx { flat: 1.0, ..z },
        "Underdog's Bravery" if melee => Fx { edge: 0.5, ..z },
        "Risky Attack" => Fx { edge: 1.0, ..z },
        "Marksmanship" if shot || throw => Fx { hit: 1.0, ..z },
        "Subtle Swap" if throw => Fx { hit: 1.0, ..z },
        "Soul Perception" => Fx { hit: 2.0, ..z },
        "Seeking Blood" => Fx { hit: 1.6, ..z },
        "Blood Thirst" if melee => Fx { flat: 1.4, ..z },
        "Deathbringer's Sight" | "Improved Critical" => Fx { crit: 1.0, ..z },
        "Covert Critical" | "Stealthy Critical" => Fx { crit: 0.3, ..z },
        "Infernal Touch" if hits => Fx { dice: 3.5, ..z },
        "Lesser Infernal Touch" | "Umbral Attack" if hits => Fx { dice: 2.5, ..z },
        "Infernal Acuity" | "Doom Lobber" if blast => Fx { hit: 1.0, ..z },
        "Arming Enhancement" if hits => Fx { hit: 2.0, flat: 2.0, ..z },
        "Sword Mastery" if melee => Fx { hit: 1.0, ..z },
        "Dolor Amarus" if hits => Fx { on_crit: 7.0, ..z },
        "Craterous Wounds" if hits => Fx { on_crit: 3.5, ..z },
        "Skullduggery Attack" if shot => Fx { sneak: 2.5, ..z },
        "Throwing Boost" | "Kushigo's Might" if throw => Fx { dice: 2.5, ..z },
        "Zephyr Connection" if throw => Fx { flat: 7.5, ..z },
        "Martial Bravery" if hits => Fx { flat: 1.0, ..z },
        "Venomous Revenge" if hits => Fx { dice: 1.0, ..z },
        // with the club that makes Strength 19 in the other hand
        "Titan Weapon" if shot => Fx { flat: 4.0, ..z },
        "Keen Attack" if shot => Fx { skill: 1.0, ..z },
        "Giantslayer" if melee => Fx { again: 1.0, edge: 0.3, ..z },
        "Tenacity" if melee => Fx { miss: 1.0, ..z },
        "Deepen the Wound" if melee => Fx { hit: 2.0, ..z },
        "Githborn Psionic Weapon" if melee && who == "Lae'zel" => Fx { dice: if text.contains("1d6") { 3.5 } else { 2.5 }, ..z },
        "Gregarious Caster" if blast => Fx { again: 1.0, ..z },
        "Spellmight" if blast => Fx { gamble: 1.0, ..z },
        "Arcane Enchantment" if blast => Fx { hit: if text.contains("+2") { 2.0 } else { 1.0 }, ..z },
        "Bull's Strength" if melee || throw => Fx { raise: (2, 20), ..z },
        "Cat's Grace" if shot => Fx { raise: (2, 20), ..z },
        _ => z,
    }
}

/// Everything an item adds for a style.
pub fn effects(db: &Db, i: &Item, style: Style, who: &str) -> Fx {
    let ability = match style {
        Style::Bow | Style::Pair => "Dexterity",
        Style::Blast => "Charisma",
        _ => "Strength",
    };
    let number = |s: &str| s.trim_start_matches('+').split([' ', ')']).next().and_then(|n| n.parse::<i32>().ok());
    let mut out = i.passives.iter().filter_map(|p| db.passive(&db.normal, p)).map(|p| effect(&p.name, &p.text, style, who)).fold(Fx::default(), |a, b| a + b);
    for b in &i.boosts {
        if let Some(n) = b.strip_suffix(" to attack rolls").and_then(number) {
            out.hit += n as f64;
        } else if let Some(n) = b.strip_suffix(" to Ranged Spell Attack rolls").filter(|_| style == Style::Blast).and_then(number) {
            out.hit += n as f64;
        } else if let Some(n) = b.strip_prefix(ability).and_then(|r| r.strip_prefix(" becomes at least ")).and_then(number) {
            out.least = out.least.max(n);
        } else if let Some((n, cap)) = b.split_once(&format!(" {ability} (up to ")) {
            out.raise = (number(n).unwrap_or(0), number(cap).unwrap_or(20));
        }
    }
    out
}

/// Which part of the body it goes on, and how many fit there.
pub fn slot(i: &Item) -> Option<(&'static str, usize)> {
    Some(match i.group.as_str() {
        "Ring" => ("Ring", 2),
        "Amulet" => ("Amulet", 1),
        "Cloak" => ("Cloak", 1),
        "Gloves" => ("Gloves", 1),
        "Helmet" => ("Helmet", 1),
        "Boots" => ("Boots", 1),
        "Clothing" | "Light Armor" | "Medium Armor" | "Heavy Armor" => ("Armour", 1),
        _ => return None,
    })
}

/// Average of `f` around a number with a part behind the point.
fn between(x: f64, f: impl Fn(i32) -> f64) -> f64 {
    let low = x.floor();
    let part = x - low;
    if part < 1e-9 { f(low as i32) } else { f(low as i32) * (1.0 - part) + f(low as i32 + 1) * part }
}

/// (chance to hit, chance to crit) with gear that helps some of the time.
fn odds(bonus: f64, ac: i32, fx: &Fx) -> (f64, f64) {
    let mix = |pick: &dyn Fn((f64, f64)) -> f64| {
        between(bonus, |b| between(fx.crit, |c| {
            let at = |e| pick(chances(b, ac, 20 - c, e));
            at(Edge::None) * (1.0 - fx.edge) + at(Edge::Advantage) * fx.edge
        }))
    };
    (mix(&|x| x.0), mix(&|x| x.1))
}

pub fn damage(s: &Split, style: Style, item: Option<&Item>, score: i32, ac: i32, fx: &Fx) -> Option<Damage> {
    let [fighter, barbarian, ranger, rogue, paladin, sorcerer, warlock] = *s;
    let level: u32 = s.iter().sum();
    let count = feats(s) as i32;
    // the feat that makes the style work comes first, then the ability up to 20
    let first = (style != Style::Blast) as i32;
    let mut score = (score + 2 * (count - first).max(0)).min(20);
    score = score.max((score + fx.raise.0).min(fx.raise.1)).max(fx.least);
    let ability = (score - 10).div_euclid(2);
    let proficiency = 2 + (level as i32 - 1) / 4;
    let strike = |bonus: f64, dice: f64, flat: f64| {
        let (h, c) = odds(bonus, ac, fx);
        (per_attack(dice, flat, h, c) + c * fx.on_crit + (1.0 - h) * fx.miss * ability.max(1) as f64, h, c)
    };

    if style == Style::Blast {
        if warlock < 2 {
            return None;
        }
        let beams = if level >= 10 { 3.0 } else if level >= 5 { 2.0 } else { 1.0 };
        let bonus = (ability + proficiency) as f64 + fx.hit;
        let flat = ability as f64 * (1.0 + fx.again) + fx.flat;
        let mut each = strike(bonus, 5.5 + fx.dice, flat).0;
        if fx.gamble > 0.0 {
            each = each.max(strike(bonus - 5.0, 10.0 + fx.dice, flat).0);
        }
        let cast = beams * each;
        // Quickened Spell: a second blast for 3 sorcery points, once a turn while they last
        let quick = if sorcerer >= 3 { (sorcerer / 3).min(3) as f64 } else { 0.0 };
        let surge = if fighter >= 2 { cast } else { 0.0 };
        return Some(Damage { opening: cast + surge + quick.min(1.0) * cast, turn: cast + (quick - 1.0).max(0.0) / 2.0 * cast });
    }

    let (mut dice, flat, enchantment) = weapon(item?)?;
    let shot = matches!(style, Style::Bow | Style::Pair);
    let set = if fighter >= 11 { 3.0 } else if [fighter, barbarian, ranger, paladin].iter().any(|n| *n >= 5) { 2.0 } else { 1.0 };
    let mut hit = (ability + proficiency + enchantment) as f64 + fx.hit + fx.skill * proficiency as f64;
    dice += fx.dice;
    // the other hand only adds the ability with a fighting style nobody here takes
    let bare = flat + enchantment as f64 + fx.flat;
    let mut plus = bare + ability as f64 * (1.0 + fx.again);
    if shot && (ranger >= 2 || fighter >= 1) {
        hit += 2.0; // Archery
    }
    if !shot && barbarian >= 1 {
        plus += if barbarian >= 9 { 3.0 } else { 2.0 }; // Rage
    }
    if style == Style::Throw && count > 0 {
        hit += ability as f64; // Tavern Brawler
        plus += ability as f64;
    }
    let all_in = style != Style::Throw && count > 0;
    let best = |plus: f64| {
        let normal = strike(hit, dice, plus);
        let brave = strike(hit - 5.0, dice, plus + 10.0);
        if all_in && brave.0 > normal.0 { brave } else { normal }
    };
    let (each, h, c) = best(plus);
    // Berserker's bonus action attack or throw, a second crossbow, and Thief's extra bonus action
    let bonus = if style == Style::Pair || (barbarian >= 3 && !shot) { 1.0 + (rogue >= 3) as u32 as f64 } else { 0.0 };
    let extra = bonus * if style == Style::Pair { best(bare).0 } else { each };
    // once a turn, if any of the turn's attacks hit
    let sneak = |attacks: f64| if shot && rogue > 0 { (rogue.div_ceil(2) as f64 * 3.5 + fx.sneak) * (1.0 - (1.0 - h).powf(attacks) + c) } else { 0.0 };
    // superiority dice, spread over the fight
    let count = if fighter >= 7 { 5.0 } else { 4.0 };
    let die = if fighter >= 10 { 5.5 } else { 4.5 };
    let maneuvers = if fighter >= 3 { count * die / 3.0 } else { 0.0 };

    let smites = if paladin >= 2 && style == Style::TwoHanded { smite((sorcerer + paladin / 2) as usize, (3.0 * (set + bonus) * h).round() as usize) * (1.0 + c / h) / 3.0 } else { 0.0 };

    let turn = set * each + extra + sneak(set + bonus) + maneuvers + smites;
    let mut opening = turn;
    if barbarian >= 3 && !shot {
        opening -= each; // going into a frenzy takes a bonus action
    }
    if fighter >= 2 {
        opening += set * each; // Action Surge
    }
    if ranger >= 3 && shot {
        opening += each + 4.5 * h; // Dread Ambusher: one more attack, with 1d8
    }
    if rogue >= 3 && style == Style::Bow {
        opening += set * each; // Assassin's Alacrity gives the action back
    }
    Some(Damage { opening, turn })
}

/// Every piece of armour and jewellery that adds damage by an act, best first:
/// (item, what the turn gains on top of `fx`).
#[allow(clippy::too_many_arguments)]
pub fn gear<'a>(db: &'a Db, p: &Places, s: &Split, style: Style, who: &str, weapon: Option<&Item>, score: i32, ac: i32, by: u32, fx: &Fx) -> Vec<(&'a Item, f64)> {
    let Some(base) = damage(s, style, weapon, score, ac, fx) else { return vec![] };
    let mut v: Vec<(&Item, f64)> = db
        .normal
        .items
        .iter()
        .filter(|i| !i.spare && slot(i).is_some())
        .map(|i| (i, effects(db, i, style, who)))
        .filter(|(i, e)| *e != Fx::default() && first(p, i).is_some_and(|f| f.0 <= by))
        .filter_map(|(i, e)| Some((i, damage(s, style, weapon, score, ac, &(*fx + e))?.turn - base.turn)))
        .filter(|x| x.1 > 0.05)
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.dedup_by(|a, b| a.0.name == b.0.name);
    v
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
        Style::Pair => w.ranged && !has("Twohanded"),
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
#[allow(clippy::too_many_arguments)]
pub fn weapons<'a>(db: &'a Db, p: &Places, s: &Split, style: Style, who: &str, score: i32, ac: i32, by: u32, fx: &Fx) -> Vec<(&'a Item, Damage)> {
    let mut v: Vec<(&Item, Damage)> = db
        .normal
        .items
        .iter()
        .filter(|i| !i.spare && fits(i, style) && first(p, i).is_some_and(|f| f.0 <= by))
        .filter(|i| style != Style::Throw || returns(db, i))
        .filter_map(|i| Some((i, damage(s, style, Some(i), score, ac, &(*fx + effects(db, i, style, who)))?)))
        .collect();
    v.sort_by(|a, b| b.1.turn.total_cmp(&a.1.turn).then(b.0.rarity.cmp(&a.0.rarity)));
    v
}

/// Every way to spend 12 levels on `from`, best three-turn fight first.
// tries every class split there is, like a wizard at a buffet
pub fn splits(from: &[&str], keep: (&str, u32), style: Style, item: Option<&Item>, score: i32, ac: i32, fx: &Fx) -> Vec<(Split, Damage)> {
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
    let mut v: Vec<(Split, Damage)> = all.into_iter().filter(|s| s[keep.0] >= keep.1).filter_map(|s| Some((s, damage(&s, style, item, score, ac, fx)?))).collect();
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
        let d = damage(&[0, 0, 0, 0, 0, 10, 2], Style::Blast, None, 17, 16, &Fx::default()).unwrap();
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

    /// The best damage gear for every plan, worked out slot by slot.
    #[test]
    fn real() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let db = crate::db::Db::load(path).unwrap();
        let p = crate::places::load(path, &db.common, &db.normal).unwrap().0;
        for b in crate::builds::BUILDS {
            let Some(own) = b.style else { continue };
            for style in if matches!(own, Style::Bow | Style::Pair) { vec![Style::Bow, Style::Pair] } else { vec![own] } {
                let s = b.split(12);
                println!("== {} {style:?}", b.who);
                for act in 1..=3 {
                    let (mut fx, mut on, mut arm): (Fx, Vec<&Item>, Option<&Item>) = (Fx::default(), vec![], None);
                    for _ in 0..12 {
                        if style != Style::Blast {
                            arm = weapons(&db, &p, &s, style, b.who, b.score(), 17, act, &fx).first().map(|x| x.0);
                        }
                        let all = fx + arm.map(|i| effects(&db, i, style, b.who)).unwrap_or_default();
                        let free = |i: &Item| slot(i).is_some_and(|(n, most)| on.iter().filter(|o| slot(o).is_some_and(|x| x.0 == n)).count() < most) && !on.iter().any(|o| o.id == i.id);
                        let Some((i, _)) = gear(&db, &p, &s, style, b.who, arm, b.score(), 17, act, &all).into_iter().find(|x| free(x.0)) else { break };
                        fx = fx + effects(&db, i, style, b.who);
                        on.push(i);
                    }
                    let all = fx + arm.map(|i| effects(&db, i, style, b.who)).unwrap_or_default();
                    let d = damage(&s, style, arm, b.score(), 17, &all).unwrap();
                    println!(" act {act}: {:.0} open {:.0} turn {:.0} | {} | {}", d.fight(), d.opening, d.turn, arm.map_or("", |i| &i.name), on.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(", "));
                    if style != Style::Blast {
                        println!("    weapons: {}", weapons(&db, &p, &s, style, b.who, b.score(), 17, act, &fx).iter().take(5).map(|(i, d)| format!("{} {:.0}", i.name, d.turn)).collect::<Vec<_>>().join(", "));
                    }
                    println!("    each alone: {}", gear(&db, &p, &s, style, b.who, arm, b.score(), 17, act, &arm.map(|i| effects(&db, i, style, b.who)).unwrap_or_default()).iter().take(16).map(|(i, d)| format!("{} {d:.1}", i.name)).collect::<Vec<_>>().join(", "));
                    if act == 3 {
                        for keep in [b.keep, ("Fighter", 0)] {
                            println!("    keep {keep:?}: {}", splits(b.against, keep, style, arm, b.score(), 17, &all).iter().take(6).map(|(s, d)| format!("{} {:.0} ({:.0}/{:.0})", name(s), d.fight(), d.opening, d.turn)).collect::<Vec<_>>().join("; "));
                        }
                    }
                }
            }
        }
    }
}
