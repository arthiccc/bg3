//! Reads the hotbar off the screen: which buttons are there and lit up, whose
//! turn it is and who's badly hurt. From that, what to press next.
// a sat nav for a bar. "in 6 seconds, stab left"

use std::collections::HashMap;

use crate::db::Db;
use crate::watch::{Strip, unit};

/// Icons are compared at this size.
const N: usize = 20;
/// Side of a button's icon, as part of the screen's height.
const SIDE: f32 = 0.0361;
/// Middle of the lowest row, up from the bottom, and from one row to the next.
const LOW: f32 = 0.0708;
const ROW: f32 = 0.0405;
const ROWS: usize = 5;
/// Right buttons are over 0.85, wrong ones under 0.7.
const SURE: f32 = 0.78;
/// With the cursor on it a button is hard to recognise, but it won't have moved.
const SAME: f32 = 0.45;
/// A button that can't be used has about half the contrast: up to 0.62, and
/// 0.70 or more for one that can.
const LIT: f32 = 0.66;
/// This much health gone is bad.
const BAD: f32 = 0.5;

struct Icon {
    key: String,
    /// brightness taken out, size 1. Corners with a level number or a plus are 0
    v: Vec<f32>,
    /// how strong the picture is before that
    size: f32,
}

/// Every icon that can be on a button.
pub struct Icons {
    all: Vec<Icon>,
    at: HashMap<String, usize>,
}

fn inside(i: usize) -> bool {
    let (x, y) = (i % N, i / N);
    x > 1 && x < 18 && y > 1 && y < 18 && !(x > 11 && !(7..=11).contains(&y))
}

/// Takes the average out and makes it size 1. Gives the size too.
fn level(v: &mut [f32]) -> f32 {
    let n = (0..N * N).filter(|i| inside(*i)).count() as f32;
    let mut mean = [0.0; 3];
    for i in (0..N * N).filter(|i| inside(*i)) {
        (0..3).for_each(|c| mean[c] += v[i * 3 + c] / n);
    }
    for i in 0..N * N {
        (0..3).for_each(|c| v[i * 3 + c] = if inside(i) { v[i * 3 + c] - mean[c] } else { 0.0 });
    }
    let size = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.iter_mut().for_each(|x| *x /= size + 1e-3);
    size
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// How much of each source pixel goes into each of `n` ones, from `at`, `long`
/// wide altogether.
fn shares(at: f32, long: f32, n: usize, end: usize) -> Vec<Vec<(usize, f32)>> {
    let step = long / n as f32;
    (0..n)
        .map(|i| {
            let (a, b) = (at + step * i as f32, at + step * (i + 1) as f32);
            let whole = a.max(0.0) as usize..(b.ceil().max(0.0) as usize).min(end);
            whole.map(|p| (p, ((b.min(p as f32 + 1.0) - a.max(p as f32)) / step).max(0.0))).collect()
        })
        .collect()
}

/// Averages a box of an image into fewer pixels. `get` gives one.
fn shrink(xs: &[Vec<(usize, f32)>], ys: &[Vec<(usize, f32)>], get: impl Fn(usize, usize) -> [f32; 3]) -> Vec<[f32; 3]> {
    let mut out = vec![];
    for row in ys {
        let mut line = vec![[0.0f32; 3]; xs.len()];
        for &(y, a) in row {
            for (to, col) in line.iter_mut().zip(xs) {
                for &(x, b) in col {
                    let p = get(x, y);
                    (0..3).for_each(|c| to[c] += p[c] * a * b);
                }
            }
        }
        out.extend(line);
    }
    out
}

impl Icons {
    /// Has to be called while the app still has the icon sheets.
    pub fn new(db: &Db) -> Icons {
        let mut all: Vec<Icon> = vec![];
        for (key, i) in &db.icons {
            if !["Action_", "Spell_", "Target_", "Projectile_", "Skill_"].iter().any(|p| key.starts_with(p)) {
                continue;
            }
            let Some(s) = db.sheets.get(i.sheet) else { continue };
            let [u1, v1, u2, v2] = i.uv;
            let (x, y) = ((u1 * s.w as f32).round(), (v1 * s.h as f32).round());
            let side = ((u2 * s.w as f32).round() - x, (v2 * s.h as f32).round() - y);
            if side.0 < 8.0 || side.1 < 8.0 {
                continue;
            }
            let mut v: Vec<f32> = shrink(&shares(x, side.0, N, s.w), &shares(y, side.1, N, s.h), |x, y| {
                let p = s.px.get(y * s.w + x).copied().unwrap_or_default();
                let a = p[3] as f32 / 255.0;
                // the button behind it
                [p[0] as f32 * a + 38.0 * (1.0 - a), p[1] as f32 * a + 32.0 * (1.0 - a), p[2] as f32 * a + 32.0 * (1.0 - a)]
            })
            .concat();
            let size = level(&mut v);
            all.push(Icon { key: key.clone(), v, size });
        }
        all.sort_by(|a, b| a.key.cmp(&b.key));
        let at = all.iter().enumerate().map(|(n, i)| (i.key.clone(), n)).collect();
        Icons { all, at }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Button {
    /// middle, in the game's pixels
    pub at: (f32, f32),
    pub lit: bool,
}

/// The strip made smaller, so a button is N pixels wide.
struct Small {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
    /// small pixels in a real one
    by: f32,
}

fn small(s: &Strip) -> Small {
    let by = N as f32 / (SIDE * unit(s.size));
    let high = s.rgb.len() / s.width.max(1);
    let (w, h) = ((s.width as f32 * by) as usize, (high as f32 * by) as usize);
    // 720p buttons are 26 pixels, so this is always shrinking
    let px = shrink(&shares(0.0, w as f32 / by, w, s.width), &shares(0.0, h as f32 / by, h, high), |x, y| s.rgb[y * s.width + x].map(|c| c as f32));
    Small { w, h, px, by }
}

impl Small {
    fn cell(&self, x: usize, y: usize) -> (Vec<f32>, f32) {
        let mut v = vec![0.0; N * N * 3];
        for row in 0..N {
            for col in 0..N {
                v[(row * N + col) * 3..][..3].copy_from_slice(&self.px[(y + row) * self.w + x + col]);
            }
        }
        let size = level(&mut v);
        (v, size)
    }
}

/// A button cut from the strip itself, with its corner at x and y.
fn exact(s: &Strip, x: f32, y: f32) -> (Vec<f32>, f32) {
    let (side, high) = (SIDE * unit(s.size), s.rgb.len() / s.width.max(1));
    let mut v = shrink(&shares(x, side, N, s.width), &shares(y, side, N, high), |x, y| s.rgb[y * s.width + x].map(|c| c as f32)).concat();
    let size = level(&mut v);
    (v, size)
}

/// Finds each of these icons on the hotbar.
pub fn find(s: &Strip, icons: &Icons, keys: &[&str]) -> Vec<Option<Button>> {
    let sm = small(s);
    let wanted: Vec<Option<usize>> = keys.iter().map(|k| icons.at.get(*k).copied()).collect();
    if sm.w <= N || sm.h <= N {
        return vec![None; keys.len()];
    }
    let u = unit(s.size);
    let ys: Vec<usize> = (0..ROWS)
        .flat_map(|r| {
            let mid = (s.size.1 as f32 - (LOW + ROW * r as f32) * u - s.at.1 as f32) * sm.by - N as f32 / 2.0;
            [-2.0, 0.0, 2.0].map(|d| (mid + d).round())
        })
        .filter(|y| *y >= 0.0 && *y as usize + N <= sm.h)
        .map(|y| y as usize)
        .collect();
    // every other place first, then around the good ones
    let mut good: Vec<Vec<(f32, usize, usize)>> = vec![vec![]; keys.len()];
    for y in ys {
        for x in (0..sm.w - N).step_by(2) {
            let (v, size) = sm.cell(x, y);
            if size < 60.0 {
                continue;
            }
            for (n, k) in wanted.iter().enumerate() {
                let Some(k) = k else { continue };
                let fit = dot(&v, &icons.all[*k].v);
                if fit > 0.35 {
                    good[n].push((fit, x, y));
                }
            }
        }
    }
    let mut out = vec![];
    for (n, k) in wanted.iter().enumerate() {
        let Some(k) = *k else {
            out.push(None);
            continue;
        };
        good[n].sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut seen: Vec<(usize, usize)> = vec![];
        let mut hit = None;
        for &(_, x, y) in &good[n] {
            if seen.iter().any(|s| s.0.abs_diff(x) < 8 && s.1.abs_diff(y) < 8) {
                continue;
            }
            if seen.len() == 5 {
                break;
            }
            seen.push((x, y));
            // now on the screen itself, to land right on it
            let (cx, cy) = (x as f32 / sm.by, y as f32 / sm.by);
            let step = 0.5 / sm.by;
            let near = (0..81).map(|d| (cx + ((d % 9) as f32 - 4.0) * step, cy + ((d / 9) as f32 - 4.0) * step));
            let Some((fit, x, y, v, size)) = near.map(|(x, y)| { let (v, size) = exact(s, x, y); (dot(&v, &icons.all[k].v), x, y, v, size) }).max_by(|a, b| a.0.total_cmp(&b.0)) else { continue };
            if fit < SURE {
                continue;
            }
            // it has to be the best one for this button, not just a good one: the
            // flourishes differ by a detail. Another version of the same picture
            // is fine
            let want = &icons.all[k];
            let lost = icons.all.iter().any(|i| !i.key.starts_with(&want.key) && !want.key.starts_with(&i.key) && dot(&v, &i.v) > fit + 1e-4 && dot(&i.v, &want.v) < 0.995);
            let half = SIDE * u / 2.0;
            let at = (x + half + s.at.0 as f32, y + half + s.at.1 as f32);
            if !lost {
                hit = Some(Button { at, lit: size / want.size > LIT });
                break;
            }
        }
        out.push(hit);
    }
    out
}

/// The button that was here a moment ago, if it still is.
fn still(s: &Strip, icons: &Icons, key: &str, at: (f32, f32)) -> Option<Button> {
    let (i, half) = (&icons.all[*icons.at.get(key)?], SIDE * unit(s.size) / 2.0);
    let (v, size) = exact(s, at.0 - half - s.at.0 as f32, at.1 - half - s.at.1 as f32);
    (dot(&v, &i.v) > SAME).then(|| Button { at, lit: size / i.size > LIT })
}

/// The round button on the right. It's as far from the middle as the portrait.
pub fn end_turn(s: &Strip, off: f32) -> (f32, f32) {
    let u = unit(s.size);
    (s.size.0 as f32 / 2.0 + off * u, s.size.1 as f32 - 0.086 * u)
}

fn pixel(s: &Strip, x: f32, y: f32) -> Option<[f32; 3]> {
    let (x, y) = (x - s.at.0 as f32, y - s.at.1 as f32);
    (x >= 0.0 && y >= 0.0 && (x as usize) < s.width).then(|| s.rgb.get(y as usize * s.width + x as usize))?.map(|p| p.map(|c| c as f32))
}

/// Blue is your turn, red is someone else's, brown is no fight.
pub fn my_turn(s: &Strip, off: f32) -> bool {
    let (x, y) = end_turn(s, off);
    let r = 0.03 * unit(s.size);
    let mut sum = [0.0; 3];
    for i in 0..400 {
        let (a, b) = ((i % 20) as f32 / 9.5 - 1.0, (i / 20) as f32 / 9.5 - 1.0);
        if let Some(p) = pixel(s, x + a * r, y + b * r) {
            (0..3).for_each(|c| sum[c] += p[c]);
        }
    }
    sum[2] > sum[0] * 1.4 && sum[2] > 400.0 * 40.0
}

fn red([r, g, b]: [f32; 3]) -> bool {
    r > 70.0 && r > 1.7 * g && r > 1.2 * b
}

/// How much of the selected one's health is gone, 0 to 1. The game fills the
/// portrait with red from the bottom.
pub fn hurt(s: &Strip, off: f32) -> f32 {
    let u = unit(s.size);
    let (x, y, r) = (s.size.0 as f32 / 2.0 - off * u, s.size.1 as f32 - 0.086 * u, 0.0545 * u);
    let rows: Vec<bool> = (0..40)
        .map(|i| {
            let b = 1.0 - (i as f32 + 0.5) / 20.0;
            let half = (1.0 - b * b).sqrt() * 0.8;
            (0..24).filter(|k| pixel(s, x + r * half * (*k as f32 / 11.5 - 1.0), y + r * b).is_some_and(red)).count() > 9
        })
        .collect();
    let top = (1..40).rev().find(|i| rows[*i] && rows[i - 1]).map_or(0, |i| i + 1);
    // the numbers hide some of it
    if rows[..top].iter().filter(|r| **r).count() * 5 < top * 2 { 0.0 } else { top as f32 / 40.0 }
}

/// Someone in the party has lost half their health or more.
pub fn friend_hurt(s: &Strip) -> bool {
    let (w, px) = &s.party;
    if *w == 0 {
        return false;
    }
    let u = unit(s.size);
    let (mut run, mut gap) = (0, 0);
    for row in px.chunks_exact(*w) {
        let n = row.iter().filter(|p| { let p = p.map(|c| c as f32); red(p) && p[2] > 1.02 * p[1] }).count();
        if n * 10 > w * 7 {
            run += 1 + gap;
            gap = 0;
        } else {
            gap += 1;
            if gap as f32 > 0.018 * u {
                (run, gap) = (0, 0);
            }
        }
        if run as f32 > 0.09 * u * BAD {
            return true;
        }
    }
    false
}

/// Spells that need concentration: (name, icon). Casting one ends the other.
type Hold = (&'static str, &'static str);

const LAEZEL: &[Hold] = &[
    ("Spirit Guardians", GUARD),
    ("Bless", "Spell_Enchantment_Bless"),
    ("Guidance", "Spell_Divination_Guidance"),
    ("Resistance", "Spell_Abjuration_Resistance"),
    ("Shield of Faith", "Spell_Abjuration_ShieldOfFaith"),
    ("Divine Favour", "Spell_Evocation_DivineFavor"),
    ("Magic Weapon", "Spell_Transmutation_MagicWeapon"),
    ("Crusader's Mantle", "Spell_Evocation_CrusadersMantle"),
    ("Enhance Ability", "Spell_Transmutation_EnhanceAbility"),
];
const ASTARION: &[Hold] = &[
    ("Greater Invisibility", VANISH),
    ("Invisibility", "Spell_Illusion_Invisibility"),
    ("Hypnotic Pattern", "Spell_Illusion_HypnoticPattern"),
    ("Faerie Fire", "Spell_Evocation_FaerieFire"),
    ("Hold Person", "Spell_Enchantment_HoldPerson"),
    ("Fog Cloud", "Spell_Conjuration_FogCloud"),
];

pub fn holds(who: &str) -> &'static [Hold] {
    match who {
        "Lae'zel" => LAEZEL,
        "Astarion" => ASTARION,
        _ => &[],
    }
}

/// The spell that's being kept up. It shows as a small round icon under the
/// portrait.
fn held(s: &Strip, off: f32, icons: &Icons, who: &str) -> Option<Hold> {
    let u = unit(s.size);
    let (x, y) = (s.size.0 as f32 / 2.0 - (off + 0.0694) * u, s.size.1 as f32 - 0.0193 * u);
    let round = |v: &[f32]| {
        let on = |i: usize| ((i % N) as f32 - 9.5).powi(2) + ((i / N) as f32 - 9.5).powi(2) < 70.0;
        let n = (0..N * N).filter(|i| on(*i)).count() as f32;
        let mut mean = [0.0; 3];
        (0..N * N).filter(|i| on(*i)).for_each(|i| (0..3).for_each(|c| mean[c] += v[i * 3 + c] / n));
        let mut out: Vec<f32> = (0..N * N * 3).map(|k| if on(k / 3) { v[k] - mean[k % 3] } else { 0.0 }).collect();
        let size = out.iter().map(|x| x * x).sum::<f32>().sqrt() + 1e-3;
        out.iter_mut().for_each(|x| *x /= size);
        out
    };
    // corners were cut from the icon, which is fine: they're outside the circle
    let mut all: Vec<(Hold, Vec<f32>, f32)> = holds(who).iter().filter_map(|h| Some((*h, round(&icons.all[*icons.at.get(h.1)?].v), 0.0))).collect();
    for side in [0.0195, 0.0215, 0.0235] {
        for d in 0..49 {
            let (dx, dy) = ((d % 7) as f32 - 3.0, (d / 7) as f32 - 3.0);
            let (x, y, side) = (x + dx * 0.0014 * u - side * u / 2.0, y + dy * 0.0014 * u - side * u / 2.0, side * u);
            let v: Vec<f32> = (0..N * N).flat_map(|i| pixel(s, x + side * ((i % N) as f32 + 0.5) / N as f32, y + side * ((i / N) as f32 + 0.5) / N as f32).unwrap_or_default()).collect();
            let v = round(&v);
            all.iter_mut().for_each(|h| h.2 = h.2.max(dot(&v, &h.1)));
        }
    }
    all.into_iter().filter(|h| h.2 > 0.6).max_by(|a, b| a.2.total_cmp(&b.2)).map(|h| h.0)
}

const GUARD: &str = "Spell_Conjuration_SpiritGuardians";
const VANISH: &str = "Spell_Illusion_GreaterInvisibility";
const WEAPON: &str = "Spell_Evocation_SpiritualWeapon";
const SURGE: &str = "Skill_Fighter_ActionSurge";
const SWING: &str = "Target_MainHandAttack";

/// For each: what it's called, and its icon. From each group only the first one
/// that can be used counts.
type Group = &'static [(&'static str, &'static str)];

struct Moves {
    who: &'static str,
    fine: &'static [Group],
    /// they're badly hurt themselves
    bad: &'static [Group],
    /// someone else is: this comes before the usual
    help: Group,
}

// the comfort plans, as buttons
const MOVES: &[Moves] = &[
    Moves {
        who: "Astarion",
        fine: &[&[("Sneak Attack", "Action_SneakAttack_Ranged")], &[("Slashing Flourish", "Action_SlashingFlourish_Ranged"), ("Shoot", "Projectile_MainHandAttack")], &[("Hide", "Action_Hide_Regular")]],
        bad: &[&[("Greater Invisibility", VANISH), ("Dimension Door", "Spell_Conjuration_DimensionDoor")], &[("Healing Word", "Spell_Evocation_HealingWord"), ("Hide", "Action_Hide_Regular")]],
        help: &[("Healing Word", "Spell_Evocation_HealingWord")],
    },
    Moves {
        who: "Lae'zel",
        fine: &[&[("Spirit Guardians", GUARD), ("Attack", SWING)], &[("Spiritual Weapon", WEAPON)], &[("Action Surge", SURGE)]],
        bad: &[&[("Second Wind", "Skill_Fighter_SecondWind"), ("Mass Healing Word", "Spell_Evocation_MassHealingWord"), ("Healing Word", "Spell_Evocation_HealingWord")], &[("Spirit Guardians", GUARD), ("Attack", SWING)], &[("Action Surge", SURGE)]],
        help: &[("Mass Healing Word", "Spell_Evocation_MassHealingWord"), ("Healing Word", "Spell_Evocation_HealingWord")],
    },
];

/// What to press, in order.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Next {
    pub press: Vec<(&'static str, (f32, f32))>,
    /// badly hurt, or a friend is
    pub bad: bool,
    /// nothing left, and this is where End Turn is
    pub end: Option<(f32, f32)>,
    /// the spell that's up, and the buttons that would end it
    pub held: Option<&'static str>,
    pub avoid: Vec<(f32, f32)>,
}

/// Remembers what the screen doesn't show.
#[derive(Default)]
pub struct Memory {
    /// Spiritual Weapon could be used when last seen
    weapon: bool,
    /// and when it was sent out. It stays for 10 turns
    out: Option<std::time::Instant>,
    who: String,
    /// where each button was
    known: HashMap<String, (f32, f32)>,
    /// looking for the rest takes a while, so it's not done every time
    looked: Option<std::time::Instant>,
}

/// Nothing when it's not your turn.
pub fn next(s: &Strip, who: &str, off: f32, icons: &Icons, m: &mut Memory) -> Option<Next> {
    let moves = MOVES.iter().find(|m| m.who == who)?;
    if !my_turn(s, off) {
        return None;
    }
    let bad = hurt(s, off) >= BAD;
    let friend = !bad && friend_hurt(s);
    let mut groups: Vec<Group> = vec![];
    if friend {
        groups.push(moves.help);
    }
    groups.extend(if bad { moves.bad } else { moves.fine });
    let mut keys: Vec<&str> = groups.iter().flat_map(|g| g.iter().map(|x| x.1)).collect();
    let up = held(s, off, icons, who);
    if up.is_some() {
        keys.extend(holds(who).iter().map(|h| h.1));
    }
    keys.sort();
    keys.dedup();
    if m.who != who {
        (m.who, m.known, m.looked) = (who.into(), HashMap::new(), None);
    }
    let mut found: HashMap<&str, Button> = keys.iter().filter_map(|k| Some((*k, still(s, icons, k, *m.known.get(*k)?)?))).collect();
    if m.looked.is_none_or(|t| t.elapsed().as_millis() > 1500) {
        keys.retain(|k| !found.contains_key(k));
        found.extend(keys.iter().zip(find(s, icons, &keys)).filter_map(|(k, b)| Some((*k, b?))));
        m.looked = Some(std::time::Instant::now());
    }
    m.known.extend(found.iter().map(|(k, b)| (k.to_string(), b.at)));
    if let Some(b) = found.get(WEAPON) {
        if m.weapon && !b.lit {
            m.out = Some(std::time::Instant::now());
        }
        m.weapon = b.lit;
    }
    let out = m.out.is_some_and(|t| t.elapsed().as_secs() < 600);
    let swing = found.get(SWING).is_some_and(|b| b.lit);
    let mut press: Vec<(&'static str, (f32, f32))> = vec![];
    for (n, g) in groups.iter().enumerate() {
        // a heal for a friend takes the bonus action, and so do these
        let spent = friend && n > 0 && !press.is_empty() && press[0].0.contains("Healing Word");
        let one = g.iter().find(|(name, key)| {
            found.get(key).is_some_and(|b| b.lit)
                && !(*key == WEAPON && (out || spent))
                && !(*name == "Hide" && spent)
                && !(*key == SURGE && swing)
                && !(*key == GUARD && up.is_some())
                && !(*key == VANISH && up.is_some_and(|u| u.1 == VANISH))
        });
        if let Some((name, key)) = one {
            press.push((name, found[key].at));
        }
    }
    // with nothing recognised it's better to say nothing
    let end = (press.is_empty() && !found.is_empty()).then(|| end_turn(s, off));
    let avoid = holds(who).iter().filter(|_| up.is_some()).filter_map(|h| found.get(h.1)).filter(|b| b.lit).map(|b| b.at).filter(|at| press.iter().all(|p| p.1 != *at)).collect();
    Some(Next { press, bad: bad || friend, end, held: up.map(|u| u.0), avoid })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up icons: blobs, different for each.
    fn made_up() -> Icons {
        let mut all = vec![];
        for (n, key) in ["Action_One", "Action_Two", "Action_Two_2", "Action_Three", "Spell_Four"].iter().enumerate() {
            let n = if *key == "Action_Two_2" { 1 } else { n };
            let mut v: Vec<f32> = (0..N * N).flat_map(|i| look(n, (i % N) as f32 / N as f32, (i / N) as f32 / N as f32)).collect();
            let size = level(&mut v);
            all.push(Icon { key: key.to_string(), v, size });
        }
        let at = all.iter().enumerate().map(|(n, i)| (i.key.clone(), n)).collect();
        Icons { all, at }
    }
    fn look(n: usize, x: f32, y: f32) -> [f32; 3] {
        let k = n as f32 * 1.7;
        [130.0 + 90.0 * (x * (6.0 + k) + k).sin() * (y * 7.0).cos(), 130.0 + 90.0 * (y * (5.0 + k)).sin(), 130.0 + 90.0 * (x * 4.0 + y * 6.0 * (k + 1.0)).cos()]
    }

    #[test]
    fn finds_buttons() {
        let icons = made_up();
        for size in [(1280, 720), (1920, 1080), (2560, 1440), (3440, 1440), (1920, 1200)] {
            let (left, top, right, low) = crate::watch::area(size);
            let (u, w) = (unit(size), right - left);
            let half = SIDE * u / 2.0;
            // one that can be used, one that can't, on different rows
            let spots = [(0, size.0 as f32 / 2.0 - 0.21 * u, LOW, 1.0), (1, size.0 as f32 / 2.0 + 0.13 * u, LOW + 2.0 * ROW, 0.5)];
            let rgb = (top..low)
                .flat_map(|y| (left..right).map(move |x| (x, y)))
                .map(|(x, y)| {
                    for (n, mx, up, bright) in spots {
                        let (a, b) = ((x as f32 + 0.5 - mx + half) / (2.0 * half), (y as f32 + 0.5 - (size.1 as f32 - up * u) + half) / (2.0 * half));
                        if (0.0..1.0).contains(&a) && (0.0..1.0).contains(&b) {
                            return look(n, a, b).map(|c| (c * bright) as u8);
                        }
                    }
                    [30, 26, (20 + (x + y) % 9) as u8]
                })
                .collect();
            let s = Strip { size, at: (left, top), width: w, grey: vec![], rgb, party: (0, vec![]) };
            let got = find(&s, &icons, &["Action_One", "Action_Two", "Action_Three", "Nothing"]);
            for (g, (_, x, up, bright)) in got.iter().zip(spots) {
                let g = g.unwrap_or_else(|| panic!("{size:?} missed one"));
                assert!((g.at.0 - x).abs() < 3.0 && (g.at.1 - size.1 as f32 + up * u).abs() < 3.0, "{size:?} {g:?}");
                assert_eq!(g.lit, bright == 1.0, "{size:?}");
                assert_eq!(still(&s, &icons, "Action_One", got[0].unwrap().at).map(|b| b.lit), Some(true));
            }
            assert_eq!(got[2..], [None, None], "{size:?}");
            assert!(!my_turn(&s, 0.488) && hurt(&s, 0.488) == 0.0 && !friend_hurt(&s));
        }
        let none = Strip { size: (10, 10), at: (0, 0), width: 0, grey: vec![], rgb: vec![], party: (0, vec![]) };
        assert_eq!(find(&none, &icons, &["Action_One"]), [None]);
        assert!(!my_turn(&none, 0.488) && hurt(&none, 0.488) == 0.0);
    }

    /// Needs the game and screenshots of it.
    #[test]
    fn bars() {
        let (Ok(game), Ok(dir)) = (std::env::var("BG3_PATH"), std::env::var("BG3_BARS")) else { return };
        let db = Db::load(std::path::Path::new(&game)).unwrap();
        let icons = Icons::new(&db);
        println!("{} icons", icons.all.len());
        // the lists against the game's own data
        for (name, key) in LAEZEL.iter().chain(ASTARION) {
            let r = db.rules(false);
            let s: Vec<_> = r.spells.iter().filter(|s| s.name == *name && s.icon == *key).collect();
            assert!(!s.is_empty() && s.iter().any(|s| s.concentration), "{name} {}", s.len());
        }
        for x in crate::overlay::notes("Lae'zel").iter().chain(crate::overlay::notes("Astarion")) {
            let r = db.rules(false);
            let s: Vec<_> = r.spells.iter().filter(|s| s.name == x.0).collect();
            let up = s.iter().any(|s| s.concentration && !s.classes.is_empty());
            println!("{}: {} found, concentration {up}", x.0, s.len());
            assert!(!s.is_empty(), "{}", x.0);
            assert_eq!(up, LAEZEL.iter().chain(ASTARION).any(|h| h.0 == x.0), "{}", x.0);
        }
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).collect();
        files.sort();
        for f in files {
            let s = crate::watch::picture(&f).unwrap();
            let Some((who, off)) = crate::watch::who(&s) else { continue };
            let t = std::time::Instant::now();
            let n = next(&s, who, off, &icons, &mut Memory::default());
            if let (Some(n), Ok(to)) = (&n, std::env::var("BG3_OUT")) {
                let p = crate::arrows::draw(s.size, &n.press.iter().map(|x| x.1).collect::<Vec<_>>(), n.end, n.bad, &n.avoid, true);
                let name = f.file_stem().unwrap().to_string_lossy().into_owned();
                std::fs::write(format!("{to}/{name}_{}_{}_{}_{}.bgra", p.at.0, p.at.1, p.size.0, p.size.1), p.px.concat()).unwrap();
            }
            println!("{} {who} hurt {:.2} friend {} turn {} holding {} in {:?}\n   {n:?}", f.file_name().unwrap().to_string_lossy(), hurt(&s, off), friend_hurt(&s), my_turn(&s, off), held(&s, off, &icons, who).map_or("nothing", |h| h.0), t.elapsed());
            let flour = ["Action_DefensiveFlourish_Ranged", "Action_MobileFlourish_Ranged", "Action_SlashingFlourish_Melee"];
            let keys: Vec<&str> = MOVES.iter().filter(|m| m.who == who).flat_map(|m| m.fine.iter().chain(m.bad)).flat_map(|g| g.iter().map(|x| x.1)).chain(flour).collect();
            for (k, b) in keys.iter().zip(find(&s, &icons, &keys)) {
                println!("      {k} {b:?}");
                if let Some(b) = b { let half = SIDE * unit(s.size) / 2.0; println!("      ratio {:.2}", exact(&s, b.at.0 - half - s.at.0 as f32, b.at.1 - half - s.at.1 as f32).1 / icons.all[icons.at[*k]].size); }
            }
        }
    }
}
