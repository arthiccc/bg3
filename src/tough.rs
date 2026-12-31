//! How hard a build is to kill, trip or say no to, at level 12 with its act 3
//! gear on. `minmax` is about them. This one's about you, face down in grease.

use eframe::egui::{self, RichText, Ui};

use crate::builds::{Build, CONS, item, plans};
use crate::db::Db;
use crate::flow::Flow;
use crate::levelup::scores;
use crate::minmax::Style;
use crate::pages::heading;
use crate::{App, DIM, GOOD};

const AMULET: &str = "Amulet of Greater Health";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tough {
    pub hp: i32,
    /// what's left of it if someone else has the amulet. 0 if it's not in the plan
    pub bare: i32,
    pub speed: f64,
    /// Dexterity saves: bonus, whether 1d4 comes on top, rolls with the better or worse of two
    pub save: i32,
    pub d4: bool,
    pub edge: i32,
    /// better of two rolls against slipping in particular
    pub grip: bool,
    pub never_ice: bool,
    pub never_slips: bool,
    /// rough ground doesn't slow
    pub rough: bool,
    pub no_crits: bool,
    /// a way to roll two dice on every attack
    pub sure: bool,
    /// Persuasion and Deception
    pub talk: [i32; 2],
    pub talk_edge: bool,
    /// Reliable Talent, for a skill they know
    pub floor: i32,
}

/// (faces that do it, out of 20) with one die, or the better or worse of two.
fn rolled(good: usize, edge: i32) -> f64 {
    let p = good as f64 / 20.0;
    match edge {
        1.. => 1.0 - (1.0 - p) * (1.0 - p),
        0 => p,
        _ => p * p,
    }
}

/// A natural 1 means nothing on a saving throw outside of a conversation.
pub fn slip(t: &Tough, dc: i32) -> f64 {
    if t.never_slips {
        return 0.0;
    }
    let edge = (t.edge + t.grip as i32).min(1);
    let extra = if t.d4 { 1..=4 } else { 0..=0 };
    let n = extra.clone().count() as f64;
    1.0 - extra.map(|x| rolled((1..=20).filter(|d| d + t.save + x >= dc).count(), edge)).sum::<f64>() / n
}

/// Here a 1 always fails and a 20 always passes. Unless a 1 can't be rolled.
pub fn pass(bonus: i32, dc: i32, edge: bool, floor: i32) -> f64 {
    let ok = |d: i32| {
        let d = d.max(floor);
        d != 1 && (d == 20 || d + bonus >= dc)
    };
    rolled((1..=20).filter(|d| ok(*d)).count(), edge as i32)
}

pub fn tough(db: &Db, b: &Build) -> Tough {
    let level = |class: &str| b.steps.iter().filter(|s| s.0 == class).map(|s| s.2).sum::<u32>();
    let sub = |name: &str| b.steps.iter().filter(|s| s.1 == name).map(|s| s.2).sum::<u32>();
    let feat = |name: &str| b.feats.iter().any(|f| f.1 == name);
    let pick = |name: &str| b.picks.iter().any(|p| p.1.contains(&name));
    let mut on = b.wear(db, 3);
    // shields don't count as worn over there, they don't add to attacks
    on.extend(b.gear.iter().flat_map(|g| g.1).filter_map(|(n, _)| item(db, n)).rfind(|i| i.group == "Shields"));
    let has = |name: &str| on.iter().any(|i| i.name == name);
    let boosts = || on.iter().flat_map(|i| &i.boosts).map(String::as_str);
    let number = |s: &str| s.trim_start_matches('+').split(' ').next().and_then(|n| n.parse::<i32>().ok()).unwrap_or(0);

    let own = scores(b, 12);
    let mut s = own;
    for (i, name) in ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"].iter().enumerate() {
        for x in boosts() {
            if let Some((n, cap)) = x.split_once(&format!(" {name} (up to ")) {
                s[i] = s[i].max((s[i] + number(n)).min(number(cap.trim_end_matches(')'))));
            }
        }
        for x in boosts() {
            if let Some(n) = x.strip_prefix(name).and_then(|x| x.strip_prefix(" becomes at least ")) {
                s[i] = s[i].max(number(n));
            }
        }
    }
    let m = s.map(|x| (x - 10).div_euclid(2));
    let proficiency = 4;

    let first = b.steps[0].0;
    let dice: i32 = (1..=12).filter_map(|l| b.step(l).map(|x| (l, x.0))).filter_map(|(l, class)| db.classes.iter().find(|c| c.name == class).map(|c| if l == 1 { c.hp.0 } else { c.hp.1 })).sum::<i32>() + 24 * feat("Tough") as i32 + sub("Draconic Bloodline") as i32;
    let heavy = on.iter().any(|i| i.group == "Heavy Armor");

    // wood elves are born with a head start
    let mut speed = if b.who.starts_with("Halsin") { 10.5 } else { 9.0 };
    speed += 3.0 * [feat("Mobile"), level("Barbarian") >= 5 && !heavy, has("Boots of Persistence"), b.gear.iter().flat_map(|g| g.1).any(|g| g.0 == "Nyrulna")].iter().filter(|x| **x).count() as f64;
    speed += boosts().filter(|x| x.ends_with(" m movement speed")).map(number).sum::<i32>() as f64;

    let mut save = m[1] + boosts().filter(|x| x.ends_with(" to saving throws") || x.ends_with(" to saving throws (Dexterity)")).map(number).sum::<i32>();
    save += has("Helm of Balduran") as i32;
    if ["Rogue", "Ranger", "Monk", "Bard"].contains(&first) {
        save += proficiency;
    }
    if level("Paladin") >= 6 {
        save += m[5].max(1);
    }
    let better = level("Barbarian") >= 2 || boosts().any(|x| x == "Advantage on Dexterity saving throws");
    let edge = better as i32 - has("Risky Ring") as i32;

    // the skills are taken when the class has them, twice over for a rogue or a bard
    let expert = level("Rogue") > 0 || level("Bard") >= 3;
    let knows = expert || level("Paladin") > 0 || pick("Beguiling Influence");
    let skill = |n: usize, name: &str| {
        let times = match (n, expert, feat("Actor")) {
            (0, true, _) | (1, _, true) => 2,
            // paladins can lie, they just don't get taught
            (1, false, _) if level("Paladin") > 0 => 0,
            _ => knows as i32,
        };
        m[5] + times * proficiency + boosts().filter(|x| x.strip_suffix(name).is_some_and(|x| x.ends_with(' '))).map(number).sum::<i32>()
    };
    let hat = if has("The Pointy Hat") { m[3] } else { 0 };

    Tough {
        hp: dice + 12 * m[2],
        bare: if has(AMULET) { dice + 12 * (own[2] - 10).div_euclid(2) } else { 0 },
        speed,
        save,
        d4: has("Armour of Persistence"),
        edge,
        grip: pick("Aspect of the Beast: Crocodile"),
        never_ice: has("Hoarfrost Boots"),
        never_slips: has("Disintegrating Night Walkers") || has("Helldusk Boots"),
        rough: has("Ring of Free Action") || has("Boots of Persistence") || has("Helldusk Boots") || level("Ranger") >= 8 || sub("Circle of the Land") >= 6 || sub("Wildheart") >= 8,
        no_crits: boosts().any(|x| x.starts_with("Attackers can't land critical hits")),
        // Reckless Attack is for melee
        sure: has("Risky Ring") || level("Barbarian") >= 2 && b.style != Some(Style::Throw) && !b.gear.iter().flat_map(|g| g.1).any(|g| g.0 == "Gontr Mael"),
        talk: [skill(0, "Persuasion") + hat, skill(1, "Deception")],
        talk_edge: boosts().any(|x| x == "Advantage on Persuasion checks"),
        floor: if level("Rogue") >= 11 { 10 } else { 0 },
    }
}

impl App {
    /// This plan and the character's others, side by side.
    pub fn tough_part(&mut self, ui: &mut Ui, flow: &mut Flow, db: &Db, b: &Build) {
        // Astarion has two damage plans. The other one would only make it wider
        let first = plans(b.who).next().map_or(0, |x| x.0);
        let kind = |x: &Build| {
            if x.survivor() {
                "Survivor"
            } else if x.balanced() {
                "Balanced"
            } else if x.comfort() {
                "Comfort"
            } else {
                "Damage"
            }
        };
        let own = |x: &Build| if kind(b) == "Damage" { x.who == b.who } else { false };
        let shown: Vec<(usize, &Build)> = plans(b.who).filter(|(n, x)| kind(x) != "Damage" || own(x) || (kind(b) != "Damage" && *n == first)).collect();
        let ac = self.attack.ac;
        let mut fights = vec![];
        for (n, x) in &shown {
            let Some(p) = &db.places else { break };
            fights.push(*self.fights.entry((*n, ac)).or_insert_with(|| x.fight(db, p, ac)));
        }
        let all: Vec<(&str, bool, Tough)> = shown.iter().map(|(_, x)| (kind(x), x.who == b.who, tough(db, x))).collect();
        flow.part(ui, |ui| {
            if let Some((_, cons)) = CONS.iter().find(|c| b.balanced() && b.who.starts_with(c.0)) {
                heading(ui, "What's wrong with the damage plan");
                for (bad, fix) in *cons {
                    ui.label(*bad);
                    ui.label(RichText::new(*fix).color(GOOD));
                    ui.add_space(4.0);
                }
                ui.add_space(8.0);
            }
            heading(ui, "Staying alive, and talking");
            ui.label(RichText::new("At level 12 with the act 3 gear on. Nothing cast, nothing drunk").small().color(DIM));
            ui.horizontal(|ui| {
                ui.label(RichText::new("Slippery floor DC").color(DIM));
                ui.add(egui::DragValue::new(&mut self.slip_dc).range(5..=30)).on_hover_text("Whoever made the ice or grease sets it, with their spell save DC");
                ui.add_space(10.0);
                ui.label(RichText::new("Dialogue DC").color(DIM));
                ui.add(egui::DragValue::new(&mut self.talk_dc).range(2..=30)).on_hover_text("The number the game shows over the die");
            });
            let (floor, talk) = (self.slip_dc, self.talk_dc);
            let mut rows: Vec<(&str, &str, Vec<String>)> = vec![];
            let mut row = |name, hint, f: &dyn Fn(&Tough) -> String| rows.push((name, hint, all.iter().map(|x| f(&x.2)).collect()));
            let percent = |x: f64| format!("{:.0}%", x * 100.0);
            let yes = |x: bool| if x { "Yes" } else { "No" }.to_string();
            row("HP", "Class, Constitution and feats", &|t| t.hp.to_string());
            if all.iter().any(|x| x.2.bare > 0) {
                row("HP without the amulet", "There's one Amulet of Greater Health, so this is what they have if someone else wears it", &|t| if t.bare > 0 { t.bare } else { t.hp }.to_string());
            }
            row("Movement", "A turn, without Longstrider or Dash", &|t| format!("{} m", t.speed));
            row("Slowed by terrain", "Mud, webs, ice, vines", &|t| yes(!t.rough));
            row("Dexterity saves", "What decides whether they slip, and most explosions. adv is advantage, best of two rolls. dis is the worst of two, which is what the Risky Ring costs", &|t| {
                let more = match t.edge {
                    1.. => " adv",
                    0 => "",
                    _ => " dis",
                };
                format!("{:+}{}{more}", t.save, if t.d4 { "+1d4" } else { "" })
            });
            row("Chance to slip", "Each time the floor asks for a save", &|t| {
                let ice = if t.never_ice && !t.never_slips { ", not on ice" } else { "" };
                if t.never_slips { "Never".into() } else { format!("{}{ice}", percent(slip(t, floor))) }
            });
            row("Can be critically hit", "", &|t| yes(!t.no_crits));
            row("Attacks that roll a 1", "A 1 always misses. With advantage both dice have to come up 1, here from Reckless Attack or the Risky Ring. Hiding or attacking someone prone does the same", &|t| if t.sure { "0.25%" } else { "5%" }.into());
            for (n, name) in ["Persuasion", "Deception"].into_iter().enumerate() {
                row(name, "Bonus, and the chance to pass that DC. If they take the skill when their class offers it", &|t| {
                    let edge = t.talk_edge;
                    format!("{:+}, {}", t.talk[n], percent(pass(t.talk[n], talk, edge, t.floor)))
                });
            }
            if fights.iter().flatten().count() > 1 {
                let row = |f: &dyn Fn(&crate::minmax::Damage) -> f64| fights.iter().map(|d| d.map_or("n/a".into(), |d| format!("{:.0}", f(&d)))).collect();
                rows.insert(0, ("Damage in 3 turns", "Rested, against the enemy AC set under the damage numbers. Survivors aren't worked out, they aren't there for it", row(&|d| d.fight())));
                rows.insert(1, ("Damage later in the day", "The same with nothing left that needs a long rest: War Priest, spell slots, sorcery points", row(&|d| d.later())));
            }
            egui::Grid::new("tough").num_columns(1 + all.len()).striped(true).spacing([10.0, 5.0]).show(ui, |ui| {
                ui.label("");
                for (name, mine, _) in &all {
                    ui.label(if *mine { RichText::new(*name).strong().color(GOOD) } else { RichText::new(*name).color(DIM) });
                }
                ui.end_row();
                for (name, hint, cells) in &rows {
                    let label = ui.label(RichText::new(*name).color(DIM));
                    if !hint.is_empty() {
                        label.on_hover_text(*hint);
                    }
                    for (c, x) in cells.iter().zip(&all) {
                        ui.label(if x.1 { RichText::new(c).strong().color(GOOD) } else { RichText::new(c) });
                    }
                    ui.end_row();
                }
            });
            ui.label(
                RichText::new("Whoever starts a conversation rolls its checks. Guidance adds 1d4 to any of them. A 1 fails a check no matter the bonus, except with Reliable Talent (Rogue 11), which turns it into a 10. Halfling luck rerolls 1s, but no companion is a halfling")
                    .small()
                    .color(DIM),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::BUILDS;

    #[test]
    fn odds() {
        assert_eq!(pass(100, 10, false, 0), 0.95);
        assert_eq!(pass(-100, 10, false, 0), 0.05);
        assert_eq!(pass(10, 20, false, 10), 1.0);
        assert_eq!(pass(0, 11, true, 0), 0.75);
        let t = Tough { save: 0, ..Tough::default() };
        assert!((slip(&t, 11) - 0.5).abs() < 1e-9);
        assert!((slip(&Tough { grip: true, ..t.clone() }, 11) - 0.25).abs() < 1e-9);
        assert_eq!(slip(&Tough { save: 10, ..t.clone() }, 11), 0.0);
        assert!((slip(&Tough { edge: -1, ..t }, 11) - 0.75).abs() < 1e-9);
    }

    /// A survivor that dies faster than the usual plan isn't one. Needs the game.
    #[test]
    fn survivors_survive() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let db = Db::load(std::path::Path::new(&path)).unwrap();
        let mut wrong = vec![];
        for b in BUILDS.iter().filter(|b| b.survivor()) {
            let (_, usual) = plans(b.who).next().unwrap();
            assert!(!usual.survivor());
            let (new, old) = (tough(&db, b), tough(&db, usual));
            println!("{}: {new:?}\n  usual: {old:?}", b.who);
            println!("  slip at 15: {:.2}, was {:.2}. talk at 20: {:.2}, was {:.2}", slip(&new, 15), slip(&old, 15), pass(new.talk[0], 20, new.talk_edge, new.floor), pass(old.talk[0], 20, old.talk_edge, old.floor));
            let life = |t: &Tough| if t.bare > 0 { t.bare } else { t.hp };
            for (what, ok) in [
                ("HP", new.hp > old.hp),
                ("HP without the amulet", life(&new) >= life(&old)),
                ("movement", new.speed >= old.speed), // two pairs of boots never slip and there are ten people, so 15% will do
                ("slipping", slip(&new, 15) <= slip(&old, 15).max(0.15)),
                ("rough ground", new.rough || !old.rough || new.speed >= old.speed + 6.0),
            ] {
                if !ok {
                    wrong.push(format!("{}: {what}", b.who));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Less damage than the damage plan, but not by much, and nothing else worse.
    #[test]
    fn balanced_is_balanced() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let db = Db::load(path).unwrap();
        let p = crate::places::load(path, &db.common, &db.normal).unwrap().0;
        let mut wrong = vec![];
        for b in BUILDS.iter().filter(|b| b.balanced()) {
            let (_, usual) = plans(b.who).next().unwrap();
            let (new, old) = (tough(&db, b), tough(&db, usual));
            let life = |t: &Tough| if t.bare > 0 { t.bare } else { t.hp };
            println!("{}: hp {}/{} was {}/{}, {} m was {}, slip {:.2} was {:.2}, talk {:?} was {:?}", b.who, new.hp, life(&new), old.hp, life(&old), new.speed, old.speed, slip(&new, 15), slip(&old, 15), new.talk, old.talk);
            // two levels as a fighter are worth 2 HP
            let mut check = vec![("HP", life(&new) + 2 >= life(&old)), ("movement", new.speed > old.speed), ("slipping", slip(&new, 15) <= slip(&old, 15).max(0.35))];
            if let (Some(a), Some(z)) = (b.fight(&db, &p, 15), usual.fight(&db, &p, 15)) {
                println!("  damage {:.0} was {:.0}, {:.0}%. later {:.0} was {:.0}", a.fight(), z.fight(), a.fight() / z.fight() * 100.0, a.later(), z.later());
                check.push(("damage", (0.6..1.0).contains(&(a.fight() / z.fight()))));
            }
            wrong.extend(check.iter().filter(|c| !c.1).map(|c| format!("{}: {}", b.who, c.0)));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
