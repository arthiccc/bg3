//! Turns the game's formulas and tooltip markup into plain text.

use std::collections::HashMap;

/// Splits at `sep`, but not inside brackets.
pub fn split(s: &str, sep: char) -> Vec<&str> {
    let (mut depth, mut from, mut out) = (0i32, 0, vec![]);
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if c == sep && depth <= 0 => {
                out.push(s[from..i].trim());
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(s[from..].trim());
    out
}

/// "f(a, g(b, c))" -> ("f", ["a", "g(b, c)"])
pub fn call(s: &str) -> Option<(&str, Vec<&str>)> {
    let (name, rest) = s.trim().split_once('(')?;
    let ok = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    let inside = rest.strip_suffix(')')?;
    // "a(1)+b(2)" isn't one call
    let mut depth = 0;
    for c in inside.chars() {
        depth += (c == '(') as i32 - (c == ')') as i32;
        if depth < 0 {
            return None;
        }
    }
    ok.then(|| (name, split(inside, ',')))
}

/// "SleightOfHand" -> "Sleight Of Hand", "SG_Charmed" -> "Charmed"
pub fn words(s: &str) -> String {
    let s = s.trim().trim_matches('\'');
    let s = s.strip_prefix("SG_").unwrap_or(s);
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, x) in c.iter().enumerate() {
        let start = x.is_uppercase() && i > 0 && (c[i - 1].is_lowercase() || (c[i - 1].is_uppercase() && c.get(i + 1).is_some_and(|n| n.is_lowercase())));
        if (start || *x == '_') && !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
        if *x != '_' {
            out.push(*x);
        }
    }
    out
}

/// Level -> value tables, such as a cantrip's damage dice.
pub type LevelMaps = HashMap<String, Vec<(u32, String)>>;

/// "1d10 (2d10 at 5, 3d10 at 10)"
pub fn series(m: &[(u32, String)]) -> String {
    let mut steps: Vec<&(u32, String)> = vec![];
    for x in m {
        if steps.last().is_none_or(|l| l.1 != x.1) {
            steps.push(x);
        }
    }
    let Some((first, rest)) = steps.split_first() else { return String::new() };
    let rest: Vec<String> = rest.iter().map(|(l, v)| format!("{v} at {l}")).collect();
    if rest.is_empty() { first.1.clone() } else { format!("{} ({})", first.1, rest.join(", ")) }
}

/// A dice or number formula: "MainMeleeWeapon + 1d8" -> "weapon damage + 1d8"
// LevelMapValue(ProficiencyBonus)max(what)+min(who). we don't ask, we just nod
pub fn formula(s: &str, maps: &LevelMaps) -> String {
    let mut out = String::new();
    let mut rest = s.trim();
    while !rest.is_empty() {
        let n = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
        let (word, after) = rest.split_at(n);
        rest = after;
        if word.is_empty() {
            let c = rest.chars().next().unwrap();
            rest = &rest[c.len_utf8()..];
            match c {
                '+' | '-' | '*' if !out.trim().is_empty() && !out.trim_end().ends_with('(') => {
                    out.truncate(out.trim_end().len());
                    out.push_str(match c {
                        '*' => " x ",
                        '+' => " + ",
                        _ => " - ",
                    });
                }
                ' ' if out.ends_with(' ') => {}
                c => out.push(c),
            }
            continue;
        }
        if word == "LevelMapValue" && rest.starts_with('(') && let Some(end) = rest.find(')') {
            let key = rest[1..end].trim();
            out.push_str(&maps.get(key).map_or_else(|| words(key), |m| series(m)));
            rest = &rest[end + 1..];
        } else if word.chars().next().unwrap().is_ascii_digit() {
            out.push_str(word);
        } else {
            out.push_str(&match word {
                "MainMeleeWeapon" | "MainRangedWeapon" | "MainWeapon" => "weapon damage".to_string(),
                "OffhandMeleeWeapon" | "OffhandRangedWeapon" => "off-hand weapon damage".to_string(),
                "max" | "min" => word.to_string(),
                "SpellCastingAbilityModifier" => "spellcasting modifier".to_string(),
                "UnarmedDamage" => "unarmed damage".to_string(),
                w => words(w),
            });
        }
    }
    out.trim().to_string()
}

fn damage_type(t: &str) -> String {
    if t.contains("WeaponDamageType") || t.is_empty() { String::new() } else { format!(" {}", words(t)) }
}

/// "DealDamage(8d6,Fire)" -> "8d6 Fire"
pub fn param(s: &str, maps: &LevelMaps) -> String {
    match call(s) {
        Some(("DealDamage", a)) => format!("{}{}", formula(a[0], maps), a.get(1).map_or(String::new(), |t| damage_type(t))),
        Some(("Distance", a)) => format!("{} m", formula(a[0], maps)),
        Some(("RegainHitPoints", a)) => format!("{} hit points", formula(a[0], maps)),
        Some(("GainTemporaryHitPoints", a)) => format!("{} temporary hit points", formula(a[0], maps)),
        _ => formula(s, maps),
    }
}

pub fn params(s: &str, maps: &LevelMaps) -> Vec<String> {
    split(s, ';').into_iter().filter(|p| !p.is_empty()).map(|p| param(p, maps)).collect()
}

/// A tooltip with its markup removed and `[1]`, `[2]` filled in.
pub fn describe(text: &str, args: &str, maps: &LevelMaps) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let Some(end) = rest[i..].find('>') else {
            rest = &rest[i..];
            break;
        };
        if rest[i..].to_lowercase().starts_with("<br") {
            out.push('\n');
        }
        rest = &rest[i + end + 1..];
    }
    out.push_str(rest);
    for (i, p) in params(args, maps).iter().enumerate() {
        out = out.replace(&format!("[{}]", i + 1), p);
    }
    for (a, b) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")] {
        out = out.replace(a, b);
    }
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out.trim().to_string()
}

fn signed(s: &str, maps: &LevelMaps) -> String {
    let f = formula(s, maps);
    if f.starts_with(['-', '+']) { f } else { format!("+{f}") }
}

/// One bonus as a line of text. None for technical ones that do nothing a player would see.
/// Anything this doesn't know is shown as the game wrote it, never left out.
pub fn boost(s: &str, maps: &LevelMaps) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix("IF(") {
        let mut depth = 1;
        let end = rest.char_indices().find(|(_, c)| {
            depth += (*c == '(') as i32 - (*c == ')') as i32;
            depth == 0
        });
        if let Some((end, _)) = end {
            let what = boost(rest[end + 1..].trim_start_matches(':'), maps)?;
            return Some(format!("{what}, if {}", rest[..end].trim()));
        }
    }
    let Some((name, a)) = call(s) else { return Some(s.to_string()) };
    let arg = |i: usize| a.get(i).copied().unwrap_or("");
    let plus = |i: usize| signed(arg(i), maps);
    let w = |i: usize| words(arg(i));
    Some(match name {
        "Tag" | "HiddenDuringCinematic" | "ActiveCharacterLight" | "Attribute" | "BlockRegainHP" => return None,
        "CriticalHit" if (arg(0), arg(1), arg(2)) == ("AttackTarget", "Success", "Never") => "Attackers can't land critical hits on you".into(),
        "AC" => format!("{} AC", plus(0)),
        "Resistance" => format!("{} to {} damage", w(1), w(0)),
        "RollBonus" => match (arg(0), arg(1)) {
            (_, v) => {
                let on = match arg(0) {
                    "Attack" => "attack rolls".into(),
                    "SavingThrow" => "saving throws".into(),
                    "SkillCheck" => "skill checks".into(),
                    "RawAbility" => "ability checks".into(),
                    "Damage" => "damage".into(),
                    o => format!("{} rolls", words(o)),
                };
                let only = if arg(2).is_empty() { String::new() } else { format!(" ({})", w(2)) };
                format!("{} to {on}{only}", signed(v, maps))
            }
        },
        "WeaponProperty" if arg(0) == "Magical" => "Counts as magical".into(),
        "WeaponEnchantment" => format!("{} weapon enchantment (hit and damage)", plus(0)),
        "WeaponDamage" => format!("{}{} damage on hit", plus(0), damage_type(arg(1))),
        "CharacterWeaponDamage" => format!("{}{} damage with any weapon", plus(0), damage_type(arg(1))),
        "CharacterUnarmedDamage" => format!("{}{} unarmed damage", plus(0), damage_type(arg(1))),
        "DamageBonus" => format!("{}{} damage", plus(0), damage_type(arg(1))),
        "EntityThrowDamage" => format!("{}{} damage when thrown", plus(0), damage_type(arg(1))),
        "Proficiency" => format!("Proficiency: {}", w(0)),
        "ProficiencyBonus" => match arg(0) {
            "SavingThrow" => format!("Proficiency: {} saving throws", w(1)),
            _ => format!("Proficiency: {}", w(1)),
        },
        "ExpertiseBonus" => format!("Expertise: {}", w(0)),
        "Ability" => match arg(2) {
            "" => format!("{} {}", plus(1), w(0)),
            cap => format!("{} {} (up to {cap})", plus(1), w(0)),
        },
        "AbilityOverrideMinimum" => format!("{} becomes at least {}", w(0), arg(1)),
        "Skill" => format!("{} {}", plus(1), w(0)),
        "Advantage" | "Disadvantage" => {
            let on = match arg(0) {
                "AttackRoll" => "attack rolls".to_string(),
                "AttackTarget" => "attacks against the wearer".to_string(),
                "Ability" => format!("{} checks", w(1)),
                "SavingThrow" => format!("{} saving throws", w(1)),
                "AllSavingThrows" => "all saving throws".to_string(),
                "Skill" => format!("{} checks", w(1)),
                o => words(o),
            };
            format!("{name} on {on}")
        }
        "StatusImmunity" => format!("Can't be {}", w(0)),
        "SpellSaveDC" => format!("{} spell save DC", plus(0)),
        "Initiative" => format!("{} initiative", plus(0)),
        "ActionResource" => match (arg(0), arg(2)) {
            ("Movement", _) => format!("{} m movement speed", plus(1)),
            (_, "" | "0") => format!("{} {}", plus(1), w(0)),
            (_, level) => format!("{} level {level} {}", plus(1), w(0)),
        },
        "DamageReduction" if arg(1) == "Flat" => format!("Takes {} less {} damage", formula(arg(2), maps), w(0)),
        "IncreaseMaxHP" => format!("{} max HP", plus(0)),
        "ReduceCriticalAttackThreshold" => format!("Crits on a roll {} lower", arg(0)),
        "JumpMaxDistanceBonus" => format!("{} m jump distance", plus(0)),
        "DarkvisionRange" => format!("{} m darkvision", plus(0)),
        "DarkvisionRangeMin" => format!("Darkvision of at least {} m", arg(0)),
        "FallDamageMultiplier" => format!("Fall damage x {}", arg(0)),
        "CarryCapacityMultiplier" => format!("Carry capacity x {}", arg(0)),
        "IgnoreResistance" => format!("Ignores {} {}", w(0), words(&arg(1).replace("Immune", "Immunity").replace("Resistant", "Resistance"))),
        "CannotBeDisarmed" => "Can't be disarmed".into(),
        "UnlockSpell" => format!("Unlocks {}", arg(0)),
        "UnlockInterrupt" => format!("Unlocks reaction {}", arg(0)),
        _ => {
            let a: Vec<String> = a.iter().filter(|x| !x.is_empty()).map(|x| words(x)).collect();
            if a.is_empty() { words(name) } else { format!("{}: {}", words(name), a.join(", ")) }
        }
    })
}

/// "ActionPoint:1;SpellSlotsGroup:1:1:3" -> "Action, Level 3 spell slot"
pub fn cost(s: &str) -> String {
    let one = |c: &str| {
        let p: Vec<&str> = c.split(':').map(str::trim).collect();
        let n = p.get(1).copied().unwrap_or("1");
        let times = |name: String| if n == "1" { name } else { format!("{n} x {name}") };
        match p[0] {
            "ActionPoint" => times("Action".into()),
            "BonusActionPoint" => times("Bonus action".into()),
            "ReactionActionPoint" => times("Reaction".into()),
            "SpellSlotsGroup" => format!("Level {} spell slot", p.get(3).unwrap_or(&"?")),
            "Movement" => match n.strip_suffix("*MaximumMovement").or(n.strip_suffix("*Movement")) {
                Some(part) => format!("{part} x movement"),
                None => format!("{} movement", if n.ends_with('m') { n.to_string() } else { format!("{n} m") }),
            },
            o => match p.get(3).or(p.get(2)) {
                Some(l) if *l != "0" && o.contains("Slot") => times(format!("Level {l} {}", words(o))),
                _ => times(words(o.strip_suffix("Point").unwrap_or(o))),
            },
        }
    };
    split(s, ';').into_iter().filter(|c| !c.is_empty() && c.split(':').nth(1).map(str::trim) != Some("0")).map(one).collect::<Vec<_>>().join(", ")
}

// once per long rest, much like the author
pub fn cooldown(s: &str) -> String {
    match s {
        "" | "None" => String::new(),
        "OncePerTurn" | "OncePerTurnNoRealtime" => "Once per turn".into(),
        "OncePerCombat" => "Once per combat".into(),
        "OncePerRest" => "Once per long rest".into(),
        "OncePerShortRest" => "Once per short rest".into(),
        "OncePerRestPerItem" => "Once per long rest, per item".into(),
        "OncePerShortRestPerItem" => "Once per short rest, per item".into(),
        o => words(o),
    }
}

/// Average of "2d6+3". None for anything with words in it.
pub fn average(dice: &str) -> Option<f64> {
    let mut sum = 0.0;
    for part in dice.replace(' ', "").replace('-', "+-").split('+').filter(|p| !p.is_empty()) {
        let (sign, part) = part.strip_prefix('-').map_or((1.0, part), |p| (-1.0, p));
        sum += sign
            * match part.split_once('d') {
                Some((n, d)) => n.parse::<f64>().ok()? * (d.parse::<f64>().ok()? + 1.0) / 2.0,
                None => part.parse().ok()?,
            };
    }
    Some(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maps() -> LevelMaps {
        let v = (1..=12).map(|l| (l, if l < 5 { "1d10" } else if l < 10 { "2d10" } else { "3d10" }.to_string())).collect();
        HashMap::from([("D10Cantrip".to_string(), v)])
    }

    #[test]
    fn formulas() {
        let m = maps();
        assert_eq!(param("DealDamage(8d6,Fire,Magical)", &m), "8d6 Fire");
        assert_eq!(param("DealDamage(LevelMapValue(D10Cantrip),Fire)", &m), "1d10 (2d10 at 5, 3d10 at 10) Fire");
        assert_eq!(param("DealDamage(MainMeleeWeapon+1d8, MainMeleeWeaponDamageType)", &m), "weapon damage + 1d8");
        assert_eq!(param("RegainHitPoints(1d8+SpellCastingAbilityModifier)", &m), "1d8 + spellcasting modifier hit points");
        assert_eq!(param("Distance(4.5)", &m), "4.5 m");
        assert_eq!(params("50%;-2", &m), ["50%", "-2"]);
    }

    #[test]
    fn tooltips() {
        let t = "Deals [1] to <LSTag Type=\"Status\" Tooltip=\"PRONE\">Prone</LSTag> foes.<br><br><br>Then [2].";
        assert_eq!(describe(t, "DealDamage(1d6,Cold);Distance(3)", &maps()), "Deals 1d6 Cold to Prone foes.\n\nThen 3 m.");
    }

    #[test]
    fn boosts() {
        let m = maps();
        let b = |s| boost(s, &m).unwrap_or_default();
        assert_eq!(b("Resistance(Fire, Resistant)"), "Resistant to Fire damage");
        assert_eq!(b("RollBonus(SavingThrow, 1, Strength)"), "+1 to saving throws (Strength)");
        assert_eq!(b("IF(HasStatus('X',context.Target)):RollBonus(Attack, StrengthModifier)"), "+Strength Modifier to attack rolls, if HasStatus('X',context.Target)");
        assert_eq!(b("ActionResource(SpellSlot,2,1)"), "+2 level 1 Spell Slot");
        assert_eq!(b("Tag(X)"), "");
        assert_eq!(b("SomethingNew(Fire,2)"), "Something New: Fire, 2");
        assert_eq!(cost("ActionPoint:1;SpellSlotsGroup:1:1:3"), "Action, Level 3 spell slot");
        assert_eq!(cost("KiPoint:2"), "2 x Ki");
    }

    #[test]
    fn dice() {
        assert_eq!(average("8d6"), Some(28.0));
        assert_eq!(average("1d4 + 2"), Some(4.5));
        assert_eq!(average("2d6-1"), Some(6.0));
        assert_eq!(average("weapon damage"), None);
    }
}
