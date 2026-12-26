//! Where items are: placed in the world, inside containers, carried or sold by
//! someone, or handed out by a quest script. Read from the level files, the
//! treasure tables and the story scripts.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use crate::db::{Common, Loot, MODULES, Rules, data_folder, list, lookup};
use crate::pak::Paks;
use crate::text;
use crate::tree::{self, Node};

/// Levels the player is in, with their act. Everything else is a piece placed inside one of these.
/// Recipes take any extract of a kind.
const AFFINITIES: [(&str, &str); 6] =
    [("ALCH_Affinity_Fire", "Ashes"), ("ALCH_Affinity_Fey", "Essence"), ("ALCH_Affinity_Earth", "Salts"), ("ALCH_Affinity_Air", "Sublimate"), ("ALCH_Affinity_Water", "Suspension"), ("ALCH_Affinity_Shadow", "Vitriol")];

/// Maps whose biggest named area isn't what they're about.
const MAP_NAMES: [(&str, &str); 18] = [
    ("WLD_Main_001", "The Wilderness"),
    ("UnderdarkSubs_C", "Grymforge"),
    ("Cave", "Zhentarim Hideout"),
    ("SCL_Main", "Shadow-Cursed Lands"),
    ("WyrmCrossingC", "Rivington and Wyrm's Crossing"),
    ("LowerCity", "Lower City"),
    ("Undercity", "Undercity and Sewers"),
    ("HospitalBasement", "House of Healing - Morgue"),
    ("WLD_DenSubs_Zevlor", "Zevlor's Hideout"),
    ("Main", "Shattered Sanctum"),
    ("000", "Campsite"),
    ("CazadorDungeon", "Cazador's Dungeon"),
    ("Room1", "Sorcerous Vault"),
    ("Room2", "Sorcerous Vault"),
    ("Room3", "Sorcerous Vault"),
    ("Room4", "Sorcerous Vault"),
    ("Room5", "Sorcerous Vault"),
    ("Room6", "Sorcerous Vault"),
];

/// Places that only have pictures of their floors, and no map around them. The
/// one named here is the map, other floors go on top of it.
// Raphael doesn't put his house on the map. We found it anyway
const LONE: [(&str, &str); 2] = [("FloorTrigger_HoH_Upper", "House of Hope"), ("FloorTrigger_ZhenatrimBasementLowerFloor", "Zhentarim Hideout - Lower Floor")];

const WORLD: [(&str, &str); 10] = [
    ("TUT_Avernus_C", "Prologue"),
    ("WLD_Main_A", "Act 1"),
    ("CRE_Main_A", "Act 1"),
    ("SCL_Main_A", "Act 2"),
    ("INT_Main_A", "Between act 2 and 3"),
    ("BGO_Main_A", "Act 3"),
    ("CTY_Main_A", "Act 3"),
    ("IRN_Main_A", "Act 3"),
    ("END_Main", "Finale"),
    ("EPI_Main_A", "Epilogue"),
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum How {
    World,
    Inside,
    Sold,
    Carried,
    Worn,
    Quest,
    Crafted,
    Script,
    /// in a loot table that nothing in the level files uses
    Table,
}

#[derive(Clone, Debug)]
pub struct Place {
    pub how: How,
    /// the container, trader, owner or quest script
    pub who: String,
    pub act: &'static str,
    /// "Emerald Grove", or "near Goblin Camp", or the level's name
    pub area: String,
    /// as the game's map shows them
    pub at: Option<(i32, i32)>,
    /// a script hides, shows or moves it
    pub event: bool,
    /// a character that follows the story from place to place
    pub roams: bool,
    /// the story script that handles it, to find its quest
    pub script: String,
    /// journal id, for quest rewards
    pub quest: String,
    /// index into `Places::maps`
    pub map: Option<u16>,
    /// index into `Places::locks`, when it's locked
    pub lock: Option<u32>,
}

pub struct Lock {
    /// Sleight of Hand to pick it. None when it can't be picked
    pub dc: Option<u32>,
    /// (name, place) of every key that opens it
    pub keys: Vec<(String, u32)>,
}

/// One of the game's map images, and the part of the world it shows.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// name inside the virtual textures
    pub image: String,
    /// X and Z of the middle
    pub mid: [f32; 2],
    pub size: [f32; 2],
}

impl Sheet {
    pub fn holds(&self, x: f32, z: f32) -> bool {
        (x - self.mid[0]).abs() <= self.size[0] / 2.0 && (z - self.mid[1]).abs() <= self.size[1] / 2.0
    }
}

pub struct Map {
    pub name: String,
    pub act: &'static str,
    pub sheet: Sheet,
    /// insides of buildings, by floor
    pub floors: Vec<(i32, Sheet)>,
    pub waypoints: Vec<(String, [f32; 2])>,
    /// what the marker says, journal id, position
    pub quests: Vec<(String, String, [f32; 2])>,
}

#[derive(Clone, Copy)]
pub struct Find {
    pub place: u32,
    /// None when it's drawn from a whole category of items
    pub chance: Option<f64>,
    pub from_level: u32,
    /// how many on average
    pub amount: f64,
}

#[derive(Default)]
pub struct Places {
    pub places: Vec<Place>,
    items: HashMap<String, Vec<Find>>,
    categories: HashMap<String, Vec<Find>>,
    /// character stats -> (shown name, icon, level, place)
    pub people: HashMap<String, Vec<(String, String, String, u32)>>,
    pub warnings: Vec<String>,
    pub maps: Vec<Map>,
    pub locks: Vec<Lock>,
    /// places of people who really are merchants. Nearly everyone has something to trade
    pub traders: Vec<u32>,
    /// loot tables with no owner in the level files, until the journal explains them
    by_table: HashMap<String, u32>,
}

/// A trader who can have an item.
pub struct Seller<'a> {
    pub who: &'a str,
    pub act: &'static str,
    pub place: &'a Place,
    /// None when it's drawn from a whole category
    pub chance: Option<f64>,
    pub amount: f64,
    pub from_level: u32,
}

impl Places {
    /// Real traders who can have it, the surest first. One entry per trader and act.
    pub fn stock(&self, i: &crate::db::Item) -> Vec<Seller<'_>> {
        let mut out: Vec<Seller> = vec![];
        let mut add = |f: &Find| {
            let place = &self.places[f.place as usize];
            if place.how != How::Sold || !self.traders.iter().any(|t| self.places[*t as usize].who == place.who) {
                return;
            }
            match out.iter_mut().find(|s| s.who == place.who && s.act == place.act) {
                Some(s) => {
                    // draws from a whole category are mostly other things
                    s.amount = match (s.chance.is_some(), f.chance.is_some()) {
                        (true, false) => s.amount,
                        _ => s.amount + f.amount,
                    };
                    s.chance = match (s.chance, f.chance) {
                        (Some(a), Some(b)) => Some(1.0 - (1.0 - a) * (1.0 - b)),
                        (a, b) => a.or(b),
                    };
                    s.from_level = s.from_level.min(f.from_level);
                    if s.place.at.is_none() {
                        s.place = place;
                    }
                }
                None => out.push(Seller { who: &place.who, act: place.act, place, chance: f.chance, amount: f.amount, from_level: f.from_level }),
            }
        };
        self.items.get(&i.id).into_iter().flatten().for_each(&mut add);
        for c in i.category.split(';').map(str::trim).filter(|c| !c.is_empty()) {
            self.categories.get(c).into_iter().flatten().for_each(&mut add);
        }
        out.sort_by(|a, b| b.chance.unwrap_or(0.0).total_cmp(&a.chance.unwrap_or(0.0)).then(b.amount.total_cmp(&a.amount)).then(a.who.cmp(b.who)));
        out
    }

    /// What it's made from.
    // salt + anything = potion. alchemy is just soup with paperwork
    pub fn recipe(&self, id: &str) -> Option<&str> {
        self.items.get(id)?.iter().map(|f| &self.places[f.place as usize]).find(|p| p.how == How::Crafted).map(|p| p.who.as_str())
    }

    /// Sure sources, unsorted. For filtering the whole list quickly.
    pub fn sure(&self, id: &str) -> impl Iterator<Item = &Place> {
        self.items.get(id).into_iter().flatten().filter(|f| f.chance.is_some_and(|c| c > 0.999)).map(|f| &self.places[f.place as usize])
    }

    /// Gives quest rewards their journal titles.
    pub fn name_quests(&mut self, tables: &HashMap<String, (String, String)>) {
        for (t, (name, quest)) in tables {
            if let Some(p) = self.by_table.get(t).map(|i| &mut self.places[*i as usize]) {
                p.how = How::Quest;
                p.who.clone_from(name);
                p.quest.clone_from(quest);
            }
        }
    }

    /// Best sources first. `category` is the item's ObjectCategory.
    pub fn of(&self, id: &str, category: &str) -> Vec<Find> {
        let mut v = self.items.get(id).cloned().unwrap_or_default();
        for c in category.split(';').map(str::trim).filter(|c| !c.is_empty()) {
            v.extend(self.categories.get(c).into_iter().flatten().copied());
        }
        v.sort_by(|a, b| {
            let key = |f: &Find| (f.chance.is_none(), self.places[f.place as usize].how);
            b.chance.unwrap_or(0.0).total_cmp(&a.chance.unwrap_or(0.0)).then(key(a).cmp(&key(b))).then(a.place.cmp(&b.place))
        });
        // one line for things that read the same
        let mut seen = HashSet::new();
        v.retain(|f| {
            let p = &self.places[f.place as usize];
            seen.insert((p.how, p.who.clone(), p.act, p.area.clone(), p.at))
        });
        v
    }
}

// ----------------------------------------------------------------- tables

#[derive(Default, Clone)]
struct Subtable {
    /// (how many, weight). None: every entry drops.
    counts: Option<Vec<(u32, f64)>>,
    from_level: u32,
    /// 0 for no end
    to_level: u32,
    entries: Vec<(String, f64)>,
}

#[derive(Default)]
pub struct Tables(HashMap<String, Vec<Subtable>>);

/// What a table gives: an item, or anything of a category.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Drop {
    Item(String),
    Category(String),
}

#[derive(Default)]
pub struct Drops(HashMap<Drop, (f64, u32, f64)>);

impl Drops {
    /// Named items and their chance.
    pub fn items(&self) -> impl Iterator<Item = (&str, f64)> {
        self.0.iter().filter_map(|(d, (p, ..))| if let Drop::Item(id) = d { Some((id.as_str(), *p)) } else { None })
    }
}

/// What reading the quests needs afterwards.
pub struct Rest {
    /// everyone with a name, by it
    pub folk: HashMap<String, Folk>,
    pub paks: Paks,
    pub tables: Tables,
    /// by character guid
    pub names: HashMap<String, Person>,
}

/// What the level files say about someone.
#[derive(Clone, Default)]
pub struct Folk {
    pub stats: String,
    pub icon: String,
    pub level: String,
    pub title: String,
    pub race: String,
    pub area: String,
    pub act: &'static str,
    pub map: Option<u16>,
    pub at: Option<(i32, i32)>,
}

/// Someone placed in the world.
#[derive(Clone, Default)]
pub struct Person {
    pub name: String,
    /// "" for people who move with the story
    pub area: String,
    pub map: Option<u16>,
    pub at: Option<(i32, i32)>,
}

impl Tables {
    fn add(&mut self, src: &str) {
        let mut name = String::new();
        let mut open: Vec<Subtable> = vec![];
        let mut merge = false;
        let mut done = |name: &str, open: Vec<Subtable>, merge: bool| {
            if !name.is_empty() {
                let t = self.0.entry(name.to_string()).or_default();
                if !merge {
                    t.clear();
                }
                t.extend(open);
            }
        };
        for line in src.lines().map(str::trim) {
            let q = line.split('"').nth(1).unwrap_or("");
            if line.starts_with("new treasuretable") {
                done(&name, std::mem::take(&mut open), merge);
                (name, merge) = (q.to_string(), false);
            } else if line.starts_with("CanMerge") {
                merge = line.contains('1');
            } else if line.starts_with("new subtable") {
                let counts = (!q.trim().starts_with('-')).then(|| {
                    q.split(';')
                        .filter_map(|p| {
                            let (n, w) = p.split_once(',').unwrap_or((p, "1"));
                            Some((n.trim().parse().ok()?, w.trim().parse().ok()?))
                        })
                        .collect()
                });
                open.push(Subtable { counts, ..Default::default() });
            } else if line.starts_with("StartLevel") {
                if let Some(s) = open.last_mut() {
                    s.from_level = q.trim().parse().unwrap_or(0);
                }
            } else if line.starts_with("EndLevel") {
                if let Some(s) = open.last_mut() {
                    s.to_level = q.trim().parse().unwrap_or(0);
                }
            } else if line.starts_with("object category")
                && let Some(s) = open.last_mut()
            {
                let weight = line.rsplit('"').next().unwrap_or("").split(',').nth(1).and_then(|w| w.trim().parse().ok()).unwrap_or(1.0);
                s.entries.push((q.to_string(), weight));
            }
        }
        done(&name, open, merge);
    }

    // loot tables inside loot tables inside loot tables. somewhere at the bottom
    // sits one (1) rotten apple, and it is laughing
    pub fn drops(&self, table: &str, memo: &mut HashMap<String, Arc<Drops>>, depth: u32) -> Arc<Drops> {
        if let Some(d) = memo.get(table) {
            return d.clone();
        }
        // stock that changes with level comes in brackets, and only one of them counts at a time
        let mut brackets: HashMap<(u32, u32), HashMap<Drop, (f64, u32, f64)>> = HashMap::new();
        // two chances at the same thing add up as "at least one"
        let put = |out: &mut HashMap<Drop, (f64, u32, f64)>, d: Drop, p: f64, from: u32, n: f64| {
            let e = out.entry(d).or_insert((0.0, from, 0.0));
            *e = (1.0 - (1.0 - e.0) * (1.0 - p), e.1.min(from), e.2 + n);
        };
        for s in self.0.get(table).into_iter().flatten().filter(|_| depth < 12) {
            let out = brackets.entry(if s.to_level > 0 { (s.from_level, s.to_level) } else { (0, 0) }).or_default();
            let total: f64 = s.entries.iter().map(|e| e.1).sum();
            for (name, weight) in s.entries.iter().filter(|e| e.1 > 0.0) {
                let p = match &s.counts {
                    None => 1.0,
                    Some(c) => {
                        let all: f64 = c.iter().map(|x| x.1).sum();
                        if all <= 0.0 { 0.0 } else { c.iter().map(|(n, w)| w / all * (1.0 - (1.0 - weight / total).powi(*n as i32))).sum() }
                    }
                };
                if p <= 0.0 {
                    continue;
                }
                let n = match &s.counts {
                    None => 1.0,
                    Some(c) => c.iter().map(|(n, w)| *n as f64 * w).sum::<f64>() / c.iter().map(|x| x.1).sum::<f64>() * weight / total,
                };
                if let Some(id) = name.strip_prefix("I_") {
                    put(out, Drop::Item(id.to_string()), p, s.from_level, n);
                } else if let Some(t) = name.strip_prefix("T_") {
                    for (d, (q, from, m)) in self.drops(t, memo, depth + 1).0.iter() {
                        // every draw of the inner table is a new chance
                        let p = match &s.counts {
                            None => *q,
                            Some(c) => c.iter().map(|(n, w)| w * (1.0 - (1.0 - weight / total * q).powi(*n as i32))).sum::<f64>() / c.iter().map(|x| x.1).sum::<f64>(),
                        };
                        put(out, d.clone(), p, (*from).max(s.from_level), n * m);
                    }
                } else {
                    put(out, Drop::Category(name.clone()), p, s.from_level, n);
                }
            }
        }
        let mut out = brackets.remove(&(0, 0)).unwrap_or_default();
        let mut best: HashMap<Drop, (f64, u32, f64)> = HashMap::new();
        for (d, x) in brackets.into_values().flatten() {
            let e = best.entry(d).or_insert(x);
            *e = (e.0.max(x.0), e.1.min(x.1), e.2.max(x.2));
        }
        for (d, x) in best {
            put(&mut out, d, x.0, x.1, x.2);
        }
        let out = Arc::new(Drops(out));
        if depth < 12 {
            memo.insert(table.to_string(), out.clone());
        }
        out
    }
}

/// (ingredients, result) of every item combination.
// "combine ashes with ashes to get ash" thank you, very cool
fn combos(src: &str) -> Vec<(Vec<String>, String)> {
    let (mut parts, mut out) = (vec![], vec![]);
    for line in src.lines().map(str::trim) {
        let q: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        if line.starts_with("new ItemCombination ") {
            parts.clear();
        } else if let ("data", [key, value]) = (line.split(' ').next().unwrap_or(""), &q[..]) {
            if key.starts_with("Object ") && !value.is_empty() {
                parts.push(value.to_string());
            } else if key.starts_with("Result ") && !value.is_empty() {
                out.push((parts.clone(), value.to_string()));
            }
        }
    }
    out
}

/// Equipment set -> stats of what's in it.
fn equipment(src: &str, out: &mut HashMap<String, Vec<String>>) {
    let mut open = String::new();
    for line in src.lines().map(str::trim) {
        let Some(q) = line.split('"').nth(1) else { continue };
        if line.starts_with("new equipment") {
            open = q.to_string();
            out.insert(open.clone(), vec![]);
        } else if line.starts_with("add equipment entry") {
            out.entry(open.clone()).or_default().push(q.to_string());
        }
    }
}

// --------------------------------------------------------------- geometry

type V3 = [f32; 3];

#[derive(Clone, Copy, Debug)]
struct Pose {
    at: V3,
    turn: [f32; 4],
    scale: f32,
}

const HERE: Pose = Pose { at: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0], scale: 1.0 };

// quaternions. do not look directly at them
fn turn(q: [f32; 4], v: V3) -> V3 {
    let [x, y, z, w] = q;
    let t = [2.0 * (y * v[2] - z * v[1]), 2.0 * (z * v[0] - x * v[2]), 2.0 * (x * v[1] - y * v[0])];
    [v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0]]
}

impl Pose {
    fn point(&self, v: V3) -> V3 {
        let r = turn(self.turn, v.map(|c| c * self.scale));
        std::array::from_fn(|i| self.at[i] + r[i])
    }
    fn back(&self, v: V3) -> V3 {
        let [x, y, z, w] = self.turn;
        turn([-x, -y, -z, w], std::array::from_fn(|i| v[i] - self.at[i])).map(|c| c / self.scale)
    }
    /// `inner` is given in this pose's space.
    fn then(&self, inner: &Pose) -> Pose {
        let ([ax, ay, az, aw], [bx, by, bz, bw]) = (self.turn, inner.turn);
        Pose {
            at: self.point(inner.at),
            turn: [
                aw * bx + ax * bw + ay * bz - az * by,
                aw * by - ax * bz + ay * bw + az * bx,
                aw * bz + ax * by - ay * bx + az * bw,
                aw * bw - ax * bx - ay * by - az * bz,
            ],
            scale: self.scale * inner.scale,
        }
    }
}

fn floats<const N: usize>(s: &str) -> Option<[f32; N]> {
    let v: Vec<f32> = s.split(' ').filter_map(|x| x.parse().ok()).collect();
    v.try_into().ok()
}

// ----------------------------------------------------------------- levels

/// Something placed in a level.
#[derive(Default)]
struct Object {
    guid: String,
    name: String,
    title: String,
    template: String,
    stats: String,
    icon: String,
    level: String,
    called: String,
    race: String,
    key: String,
    lock: String,
    is_key: String,
    global: bool,
    pose: Option<Pose>,
    loot: Loot,
    // triggers
    extents: Option<V3>,
    height: f32,
    points: Vec<[f32; 2]>,
}

fn objects(nodes: &[Node]) -> Vec<Object> {
    let mut out: Vec<Object> = vec![];
    // the object each node belongs to
    let mut owner: Vec<Option<usize>> = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        if n.id == "GameObjects" {
            owner[i] = Some(out.len());
            let g = |k: &str| n.get(k).to_string();
            out.push(Object {
                guid: g("MapKey"),
                name: g("Name"),
                title: g("DisplayName"),
                template: g("TemplateName"),
                stats: g("Stats"),
                icon: g("Icon"),
                level: g("LevelOverride"),
                called: g("Title"),
                race: g("Race"),
                key: g("Key"),
                lock: g("LockDifficultyClassID"),
                is_key: g("IsKey"),
                global: n.get("IsGlobal") == "1",
                loot: Loot { equipment: g("Equipment"), ..Default::default() },
                extents: floats(n.get("Extents")),
                height: n.get("Height").parse().unwrap_or(0.0),
                ..Default::default()
            });
            continue;
        }
        owner[i] = n.parent.and_then(|p| owner.get(p).copied().flatten());
        let Some(o) = owner[i].map(|o| &mut out[o]) else { continue };
        match n.id.as_str() {
            "Transform" if o.pose.is_none() => {
                if let Some(at) = floats(n.get("Position")) {
                    o.pose = Some(Pose { at, turn: floats(n.get("RotationQuat")).unwrap_or(HERE.turn), scale: n.get("Scale").parse().ok().filter(|s| *s > 0.0).unwrap_or(1.0) });
                }
            }
            "Points" => o.points.extend(floats::<2>(n.get("Object"))),
            _ => o.loot.node(nodes, n),
        }
    }
    out
}

struct Area {
    pose: Pose,
    extents: Option<V3>,
    height: f32,
    points: Vec<[f32; 2]>,
    name: String,
    rank: i32,
}

impl Area {
    fn holds(&self, p: V3) -> bool {
        let [x, y, z] = self.pose.back(p);
        if self.points.len() > 2 {
            // things on the floor can sit a little under the shape
            let tall = if self.height > 0.0 { self.height } else { f32::INFINITY };
            if y < -3.0 || y > tall + 1.0 {
                return false;
            }
            let mut inside = false;
            let mut b = self.points[self.points.len() - 1];
            for a in &self.points {
                if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] {
                    inside = !inside;
                }
                b = *a;
            }
            return inside;
        }
        self.extents.is_some_and(|e| x.abs() <= e[0] && y.abs() <= e[1] + 1.0 && z.abs() <= e[2])
    }
    fn size(&self) -> f32 {
        if self.points.len() > 2 {
            let mut b = self.points[self.points.len() - 1];
            let mut sum = 0.0;
            for a in &self.points {
                sum += b[0] * a[1] - a[0] * b[1];
                b = *a;
            }
            return sum.abs() / 2.0;
        }
        self.extents.map_or(f32::INFINITY, |e| 4.0 * e[0] * e[2])
    }
}

/// The guids in a script line: "S_GLO_Dammon_4b1b5b4c-...." -> "4b1b5b4c-..."
pub fn guids(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '\'')).filter_map(|w| {
        let g = w.get(w.len().checked_sub(36)?..)?;
        (g.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })).then_some(g)
    })
}

struct World<'a> {
    paks: &'a Paks,
    warnings: Vec<String>,
    seen: HashMap<String, Arc<Vec<Object>>>,
}

impl World<'_> {
    fn text_files(&mut self, top: &str, folder: &str, suffix: &str) -> Vec<(String, String)> {
        let names: Vec<String> = MODULES.iter().flat_map(|m| self.paks.list(&format!("{top}/{m}/{folder}"), suffix)).map(String::from).collect();
        let mut out = vec![];
        for n in names {
            match self.paks.text(&n) {
                Ok(t) => out.push((n, t)),
                Err(e) => self.warnings.push(e),
            }
        }
        out
    }

    /// Everything of one kind placed in a level. A later module's version of an object replaces an earlier one's.
    fn level(&mut self, level: &str, kind: &str) -> Arc<Vec<Object>> {
        let key = format!("{level}/{kind}");
        if let Some(v) = self.seen.get(&key) {
            return v.clone();
        }
        let mut all: Vec<Object> = vec![];
        let mut at: HashMap<String, usize> = HashMap::new();
        for m in MODULES {
            for top in ["Levels", "Globals"] {
                let name = format!("Mods/{m}/{top}/{level}/{kind}/_merged.lsf");
                if !self.paks.has(&name) {
                    continue;
                }
                match self.paks.read(&name).and_then(|b| tree::lsf(&b)) {
                    Ok(nodes) => {
                        for o in objects(&nodes) {
                            match at.get(&o.guid) {
                                Some(i) => all[*i] = o,
                                None => {
                                    at.insert(o.guid.clone(), all.len());
                                    all.push(o);
                                }
                            }
                        }
                    }
                    Err(e) => self.warnings.push(format!("{name}: {e}")),
                }
            }
        }
        let all = Arc::new(all);
        self.seen.insert(key, all.clone());
        all
    }

    /// The level and every piece placed in it, with where each piece sits.
    fn pieces(&mut self, c: &Common, level: &str, pose: Pose, depth: u32, out: &mut Vec<(String, Pose)>) {
        out.push((level.to_string(), pose));
        if depth > 4 {
            return;
        }
        for o in self.level(level, "LevelTemplates").iter() {
            let Some(sub) = c.sublevels.get(&o.template).filter(|s| *s != level && !s.contains("_CIN_")) else { continue };
            self.pieces(c, sub, pose.then(&o.pose.unwrap_or(HERE)), depth + 1, out);
        }
    }
}

/// "Act1_DEN_GoblinHunt" -> ("Act 1", "DEN Goblin Hunt")
/// "Mods/.../Act1_DEN_General.txt" -> "Act1_DEN_General"
pub fn stem(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or("").trim_end_matches(".txt")
}

pub fn goal(file: &str) -> (&'static str, String) {
    let name = file.rsplit('/').next().unwrap_or(file).trim_end_matches(".txt");
    let act = [("Act0", "Prologue"), ("TUT", "Prologue"), ("Act1", "Act 1"), ("Act2b", "Between act 2 and 3"), ("Act2", "Act 2"), ("Act3c", "Epilogue"), ("Act3", "Act 3")];
    let found = act.into_iter().find(|a| name.starts_with(a.0));
    let rest = found.map_or(name, |_| name.split_once('_').map_or(name, |x| x.1));
    (found.map_or("", |a| a.1), text::words(rest))
}

pub fn load(folder: &Path, c: &Common, rules: &Rules) -> Result<(Places, Rest), String> {
    let paks = Paks::open(&data_folder(folder).ok_or("The game folder is gone")?)?;
    let mut w = World { paks: &paks, warnings: vec![], seen: HashMap::new() };
    let mut out = Places::default();

    let mut tables = Tables::default();
    for (_, t) in w.text_files("Public", "Stats/Generated/TreasureTable", ".txt") {
        tables.add(&t);
    }
    let mut sets = HashMap::new();
    for (_, t) in w.text_files("Public", "Stats/Generated/Equipment", ".txt") {
        equipment(&t, &mut sets);
    }

    // area and waypoint names by key
    let mut keys: HashMap<String, String> = HashMap::new();
    for m in MODULES {
        for f in paks.list(&format!("Mods/{m}/Localization/"), ".lsf") {
            match paks.read(f).and_then(|b| tree::lsf(&b)) {
                Ok(nodes) => keys.extend(nodes.iter().filter(|n| n.id == "TranslatedStringKey").map(|n| (n.get("UUID").to_string(), lookup(&c.texts, n.get("Content"))))),
                Err(e) => w.warnings.push(format!("{f}: {e}")),
            }
        }
    }
    keys.retain(|_, v| !v.is_empty() && !v.contains("%%%"));

    // what the scripts say
    let mut subregions: HashMap<String, (String, i32)> = HashMap::new();
    let mut waypoints: HashMap<String, String> = HashMap::new();
    let mut moved: HashMap<String, String> = HashMap::new(); // object, script
    let mut handed: HashMap<String, String> = HashMap::new(); // item, who gets it or ""
    let mut stock: Vec<(String, String, String)> = vec![]; // who, table, file
    let mut given: Vec<(String, String)> = vec![]; // template, file
    let mut regions: HashMap<String, HashMap<&'static str, usize>> = HashMap::new(); // "DEN" -> how often each act
    for (file, src) in w.text_files("Mods", "Story/RawFiles/Goals/", ".txt") {
        let (act, name) = goal(&file);
        if let Some(r) = name.split(' ').next().filter(|_| !act.is_empty()) {
            *regions.entry(r.to_string()).or_default().entry(act).or_default() += 1;
        }
        for line in src.lines().map(str::trim).filter(|l| !l.starts_with("//") && l.contains('(')) {
            let name = line.split('(').next().unwrap_or_default().trim_start_matches("NOT ");
            let quoted = line.split('"').nth(1).unwrap_or("");
            if name == "DB_Subregion" {
                if let Some(g) = guids(line).next() {
                    let rank = line.trim_end_matches([')', ';', ' ']).rsplit(',').next().and_then(|r| r.trim().parse().ok()).unwrap_or(0);
                    subregions.insert(g.to_string(), (quoted.to_string(), rank));
                }
            } else if name == "DB_WaypointInfo" {
                if let (Some(g), Some(key)) = (guids(line).next(), line.split('"').nth(3)) {
                    waypoints.insert(g.to_string(), key.to_string());
                }
            } else if name.contains("TradeTreasure") {
                if tables.0.contains_key(quoted) {
                    stock.extend(guids(line).map(|g| (g.to_string(), quoted.to_string(), file.clone())));
                }
            } else {
                if matches!(name, "SetOnStage" | "ToInventory" | "PROC_SetOnStage") {
                    if let Some(g) = guids(line).next() {
                        // the savegame fixes repeat what other scripts do
                        let by = moved.entry(g.to_string()).or_default();
                        if by.is_empty() && !["Savegame", "Debug"].iter().any(|k| file.contains(k)) {
                            *by = stem(&file).to_string();
                        }
                        if name == "ToInventory" {
                            let to = handed.entry(g.to_string()).or_default();
                            if let Some(who) = guids(line).nth(1).filter(|_| to.is_empty()) {
                                *to = who.to_string();
                            }
                        }
                    }
                }
                // the forge's results: the thing it makes comes first, then its mould
                if name.ends_with("_Result") {
                    given.extend(guids(line).find(|g| c.templates.get(*g).is_some_and(|t| t.kind == "item")).map(|g| (g.to_string(), file.clone())));
                } else if ["AddTo", "CreateAt", "Reward", "GiveItem"].iter().any(|k| name.contains(k)) {
                    given.extend(guids(line).filter(|g| c.templates.get(*g).is_some_and(|t| t.kind == "item")).map(|g| (g.to_string(), file.clone())));
                }
            }
        }
    }

    // item stats by template, for templates that don't say themselves
    let mut by_root: HashMap<&str, Vec<&str>> = HashMap::new();
    for i in &rules.items {
        by_root.entry(rules.stats.get(i.kind, &i.id, "RootTemplate")).or_default().push(&i.id);
    }
    let stats_of = |template: &str| -> Option<String> {
        let t = c.templates.get(template)?;
        if !t.stats.is_empty() {
            return Some(t.stats.clone());
        }
        match by_root.get(template).map(Vec::as_slice) {
            Some([one]) => Some(one.to_string()),
            _ => Some(c.field(template, |t| &t.stats)).filter(|s| !s.is_empty()),
        }
    };
    let title = |o: &Object| {
        let own = c.say(&o.title, "");
        if own.is_empty() { c.say(&c.field(&o.template, |t| &t.name), "") } else { own }
    };

    // map images by id, and where the journal puts its markers: object -> (text, quest)
    let read = |f: &str| if f.ends_with(".lsx") { paks.text(f).and_then(|t| tree::lsx(&t)) } else { paks.read(f).and_then(|b| tree::lsf(&b)) };
    let mut images: HashMap<String, (String, String)> = HashMap::new();
    let mut goals: HashMap<String, String> = HashMap::new(); // marker, quest
    let mut marks: HashMap<String, (String, String)> = HashMap::new();
    for m in MODULES {
        for f in paks.list(&format!("Public/{m}/Content/Generated/[PAK]_Minimaps/"), ".lsf") {
            images.extend(read(f)?.iter().filter(|n| !n.get("GTexFileName").is_empty()).map(|n| (n.get("ID").to_string(), (n.get("GTexFileName").to_string(), n.get("Name").to_string()))));
        }
        for f in paks.list(&format!("Mods/{m}/Story/Journal/objective_prototypes"), "") {
            let nodes = read(f)?;
            let mut quest = "";
            for n in &nodes {
                match n.id.as_str() {
                    "Objective" => quest = n.get("QuestID"),
                    "Markers" if !n.get("Markers").is_empty() => {
                        goals.insert(n.get("Markers").to_string(), quest.to_string());
                    }
                    _ => {}
                }
            }
        }
    }
    for m in MODULES {
        for f in paks.list(&format!("Mods/{m}/Story/Journal/Markers/"), "") {
            for n in read(f)?.iter().filter(|n| n.id == "Marker") {
                if let Some(q) = goals.get(n.get("MarkerID")) {
                    marks.insert(n.get("MarkerTargetObjectUUID").to_string(), (c.say(n.get("DisplayText"), ""), q.clone()));
                }
            }
        }
    }

    let mut classes: HashMap<String, u32> = HashMap::new();
    for m in MODULES {
        for f in paks.list(&format!("Public/{m}/DifficultyClasses/"), "") {
            for n in read(f)?.iter().filter(|n| n.id == "DifficultyClass") {
                if let Some(dc) = n.get("Difficulties").split([' ', ';']).next().and_then(|d| d.parse().ok()) {
                    classes.insert(n.get("UUID").to_string(), dc);
                }
            }
        }
    }
    let mut lock_at: HashMap<(String, Option<u32>), u32> = HashMap::new(); // key and DC, lock
    let mut loose: Vec<(String, String, String, u32)> = vec![]; // key: object, what it opens, name, place
    let mut held: HashMap<String, u32> = HashMap::new(); // object, what or who has it

    let mut used: HashSet<String> = HashSet::new();
    let mut memo = HashMap::new();
    let mut folk: HashMap<String, Folk> = HashMap::new();
    let mut everyone: HashMap<String, (String, u32)> = HashMap::new();
    let mut owners: Vec<(u32, String)> = vec![]; // place, who a script gives it to
    let mut done: HashSet<(String, String)> = HashSet::new();
    for (level, act) in WORLD {
        let mut pieces = vec![];
        w.pieces(c, level, HERE, 0, &mut pieces);
        let mut areas = vec![];
        let mut stops: Vec<(V3, String)> = vec![];
        for (piece, pose) in &pieces {
            for t in w.level(piece, "Triggers").iter() {
                let (Some((key, rank)), Some(p)) = (subregions.get(&t.guid), &t.pose) else { continue };
                if let Some(name) = keys.get(key) {
                    areas.push(Area { pose: pose.then(p), extents: t.extents, height: t.height, points: t.points.clone(), name: name.clone(), rank: *rank });
                }
            }
            for i in w.level(piece, "Items").iter() {
                if let (Some(name), Some(p)) = (waypoints.get(&i.guid).and_then(|k| keys.get(k)), &i.pose) {
                    stops.push((pose.point(p.at), name.clone()));
                }
            }
        }
        areas.sort_by(|a, b| b.rank.cmp(&a.rank).then(a.size().total_cmp(&b.size())));
        let level_name = keys.get(level).cloned().unwrap_or_else(|| text::words(level));
        let area = |p: V3| {
            if let Some(a) = areas.iter().find(|a| a.holds(p)) {
                return a.name.clone();
            }
            let far = |s: &V3| (s[0] - p[0]).powi(2) + (s[2] - p[2]).powi(2);
            match stops.iter().min_by(|a, b| far(&a.0).total_cmp(&far(&b.0))) {
                Some(s) if far(&s.0) < 150.0 * 150.0 => format!("{level_name}, near {}", s.1),
                _ => level_name.clone(),
            }
        };

        // the level's maps
        let first = out.maps.len();
        let mut floors: Vec<(i32, Sheet)> = vec![];
        let mut had = HashSet::new();
        for f in MODULES.iter().rev().flat_map(|m| paks.list(&format!("Mods/{m}/Levels/{level}/WorldMap/"), ".lsf")) {
            let nodes = match read(f) {
                Ok(n) => n,
                Err(e) => {
                    w.warnings.push(format!("{f}: {e}"));
                    continue;
                }
            };
            for n in nodes.iter().filter(|n| n.id == "WorldMapMetaData") {
                let Some((image, name)) = images.get(n.get("TextureFilePath")) else { continue };
                let g = |k: &str| n.get(k).parse::<f32>().unwrap_or(0.0);
                let sheet = Sheet { image: image.clone(), mid: [g("WorldX"), g("WorldZ")], size: [g("WorldWidth"), g("WorldHeight")] };
                if sheet.size[0] <= 0.0 || sheet.size[1] <= 0.0 || !had.insert(image.clone()) {
                    continue;
                }
                if let Some(x) = LONE.iter().find(|x| name.contains(x.0)) {
                    out.maps.push(Map { name: x.1.into(), act, sheet, floors: vec![], waypoints: vec![], quests: vec![] });
                } else if !n.get("BuildingUUID").is_empty() || name.contains("_FloorTrigger_") {
                    floors.push((n.get("Floor").parse().unwrap_or(0), sheet));
                } else if !["VFX", "AstralPlaneFull", "_CIN_", "Voices"].iter().any(|k| name.contains(k)) && sheet.size[0] > 15.0 {
                    // the name of the biggest named area on it, or of the level when there are many
                    let on: Vec<&Area> = areas.iter().filter(|a| sheet.holds(a.pose.at[0], a.pose.at[2])).collect();
                    let share = |a: &Area| a.size() / (sheet.size[0] * sheet.size[1]);
                    let big = on.iter().filter(|a| share(a) <= 1.5).max_by(|a, b| a.size().total_cmp(&b.size()));
                    let short = name.rsplit("RegionTrigger_").next().unwrap_or(name);
                    let known = MAP_NAMES.iter().find(|x| x.0 == short).map(|x| x.1.to_string());
                    let label = known.unwrap_or_else(|| match big {
                        _ if name.contains("CMP_") || name.contains("Campfire") || name.to_uppercase().contains("CAMP_") => "Campsite".into(),
                        Some(a) if share(a) > 0.08 || on.len() < 4 => a.name.clone(),
                        _ if stops.iter().any(|s| sheet.holds(s.0[0], s.0[2])) => level_name.clone(),
                        _ => {
                            let mut s = short;
                            while let Some(rest) = ["WLD_", "BGO_", "SCL_", "CTY_", "CRE_", "END_", "EPI_", "DenSubs_", "VillageSubs_", "Main_A_", "S_"].iter().find_map(|p| s.strip_prefix(p)) {
                                s = rest;
                            }
                            text::words(s.trim_end_matches("_SUB").trim_end_matches("_000"))
                        }
                    });
                    out.maps.push(Map { name: label, act, sheet, floors: vec![], waypoints: vec![], quests: vec![] });
                }
            }
        }
        let on_map = |maps: &[Map], x: f32, z: f32| {
            let fits = maps.iter().enumerate().skip(first).filter(|(_, m)| m.sheet.holds(x, z));
            fits.min_by(|a, b| (a.1.sheet.size[0] * a.1.sheet.size[1]).total_cmp(&(b.1.sheet.size[0] * b.1.sheet.size[1]))).map(|x| x.0)
        };
        for f in floors {
            if let Some(m) = on_map(&out.maps, f.1.mid[0], f.1.mid[1]) {
                out.maps[m].floors.push(f);
            }
        }
        for (p, name) in &stops {
            if let Some(m) = on_map(&out.maps, p[0], p[2]) {
                out.maps[m].waypoints.push((name.clone(), [p[0], p[2]]));
            }
        }
        for (piece, pose) in &pieces {
            for kind in ["Items", "Characters", "Triggers"] {
                for o in w.level(piece, kind).iter() {
                    let (Some((text, quest)), Some(p)) = (marks.get(&o.guid), &o.pose) else { continue };
                    let p = pose.point(p.at);
                    if let Some(m) = on_map(&out.maps, p[0], p[2]) {
                        let new = (text.clone(), quest.clone(), [p[0], p[2]]);
                        if !out.maps[m].quests.contains(&new) {
                            out.maps[m].quests.push(new);
                        }
                    }
                }
            }
        }

        for (piece, pose) in &pieces {
            for kind in ["Items", "Characters"] {
                for o in w.level(piece, kind).iter() {
                    // the same piece can be placed more than once, an object in the main level can't
                    if piece == level && !done.insert((level.to_string(), o.guid.clone())) {
                        continue;
                    }
                    let Some(p) = &o.pose else { continue };
                    let p = pose.point(p.at);
                    let base = Place { how: How::World, who: String::new(), act, area: area(p), at: Some((p[0].round() as i32, p[2].round() as i32)), event: moved.contains_key(&o.guid), roams: o.global && kind == "Characters", script: moved.get(&o.guid).cloned().unwrap_or_default(), quest: String::new(), map: on_map(&out.maps, p[0], p[2]).map(|m| m as u16), lock: None };
                    let person = kind == "Characters";
                    let mut base = base;
                    // parked outside any named area until the story needs them: not a place to look
                    if base.roams && base.area.starts_with(&level_name) {
                        (base.area, base.act, base.map) = (String::new(), "", None);
                    }
                    let who = title(o);
                    // locks, and the keys for them
                    let from = |own: &str, f: fn(&crate::db::Template) -> &String| if own.is_empty() { c.field(&o.template, f) } else { own.to_string() };
                    let opens = from(&o.key, |t| &t.key);
                    let is_key = !person && from(&o.is_key, |t| &t.is_key) == "1";
                    if !person && !is_key {
                        // locks the story opens have a key that doesn't exist
                        let dc = classes.get(&from(&o.lock, |t| &t.lock)).copied().filter(|d| (1..=40).contains(d));
                        if !opens.is_empty() {
                            base.lock = Some(*lock_at.entry((opens.clone(), dc)).or_insert_with(|| {
                                out.locks.push(Lock { dc, keys: vec![] });
                                out.locks.len() as u32 - 1
                            }));
                        }
                    }
                    let add = |out: &mut Places, how: How, who: &str| {
                        out.places.push(Place { how, who: who.to_string(), ..base.clone() });
                        out.places.len() as u32 - 1
                    };

                    if person {
                        let stats = if o.stats.is_empty() { c.field(&o.template, |t| &t.stats) } else { o.stats.clone() };
                        let at = add(&mut out, How::World, "");
                        everyone.insert(o.guid.clone(), (who.clone(), at));
                        if !who.is_empty() {
                            let own = |own: &str, f: fn(&crate::db::Template) -> &String| if own.is_empty() { c.field(&o.template, f) } else { own.to_string() };
                            let race = c.races.get(&own(&o.race, |t| &t.race)).cloned().unwrap_or_default();
                            let new = Folk {
                                stats: stats.clone(),
                                icon: own(&o.icon, |t| &t.icon),
                                level: own(&o.level, |t| &t.level),
                                title: c.say(&own(&o.called, |t| &t.title), ""),
                                race,
                                area: base.area.clone(),
                                act: base.act,
                                map: base.map,
                                at: base.at.filter(|_| base.map.is_some()),
                            };
                            let level = |l: &str| l.parse::<i32>().unwrap_or(0);
                            // the first one standing somewhere counts, the rest fill in what it lacks
                            let f = folk.entry(who.clone()).or_default();
                            if f.area.is_empty() && !new.area.is_empty() {
                                (f.area, f.act, f.map, f.at) = (new.area, new.act, new.map, new.at);
                            }
                            if level(&new.level) > level(&f.level) {
                                f.level = new.level;
                            }
                            for (a, b) in [(&mut f.stats, new.stats), (&mut f.icon, new.icon), (&mut f.title, new.title), (&mut f.race, new.race)] {
                                if a.is_empty() {
                                    *a = b;
                                }
                            }
                        }
                        if !who.is_empty() && !stats.is_empty() {
                            let pick = |own: &str, f: fn(&crate::db::Template) -> &String| if own.is_empty() { c.field(&o.template, f) } else { own.to_string() };
                            out.people.entry(stats).or_default().push((who.clone(), pick(&o.icon, |t| &t.icon), pick(&o.level, |t| &t.level), at));
                        }
                    } else if is_key && !opens.is_empty() {
                        let place = add(&mut out, How::World, "");
                        if let Some(to) = handed.get(&o.guid).filter(|t| !t.is_empty()) {
                            owners.push((place, to.clone()));
                        }
                        loose.push((o.guid.clone(), opens.clone(), who.clone(), place));
                    } else if let Some(id) = if o.stats.is_empty() { stats_of(&o.template) } else { Some(o.stats.clone()) } {
                        // parked off the map until a script hands it over
                        let place = match handed.get(&o.guid).filter(|_| base.area.starts_with(&level_name)) {
                            Some(to) => {
                                let place = add(&mut out, How::Script, "");
                                let p = &mut out.places[place as usize];
                                (p.at, p.area, p.map) = (None, String::new(), None);
                                owners.push((place, to.clone()));
                                place
                            }
                            None => add(&mut out, How::World, ""),
                        };
                        out.items.entry(id).or_default().push(Find { place, chance: Some(1.0), from_level: 0, amount: 1.0 });
                    }

                    let who = if who.is_empty() { text::words(&o.name) } else { who };
                    let loot = c.loot(&o.template, &o.loot);
                    let holds = if person { How::Carried } else { How::Inside };
                    if !loot.contents.is_empty() || !loot.refs.is_empty() {
                        let place = add(&mut out, holds, &who);
                        held.extend(loot.refs.iter().map(|r| (r.clone(), place)));
                        for t in loot.contents.iter().filter(|_| loot.refs.is_empty()).filter_map(|t| Some((t, c.templates.get(t)?))) {
                            let opens = c.field(t.0, |t| &t.key);
                            if !opens.is_empty() && c.field(t.0, |t| &t.is_key) == "1" {
                                loose.push((String::new(), opens, c.say(&c.field(t.0, |t| &t.name), ""), place));
                            }
                        }
                        for id in loot.contents.iter().filter_map(|t| stats_of(t)) {
                            out.items.entry(id).or_default().push(Find { place, chance: Some(1.0), from_level: 0, amount: 1.0 });
                        }
                    }
                    for (how, names) in [(holds, &loot.tables), (How::Sold, &loot.trade)] {
                        if names.iter().all(|t| t == "Empty") {
                            continue;
                        }
                        let place = add(&mut out, how, &who);
                        for t in names {
                            used.insert(t.clone());
                            put(&mut out, &tables.drops(t, &mut memo, 0), place);
                        }
                    }
                    if person && let Some(set) = sets.get(&loot.equipment).filter(|s| !s.is_empty()) {
                        let place = add(&mut out, How::Worn, &who);
                        for id in set {
                            out.items.entry(id.clone()).or_default().push(Find { place, chance: Some(1.0), from_level: 0, amount: 1.0 });
                        }
                    }
                }
            }
        }
        w.seen.clear(); // the next level uses other pieces
    }

    for (place, who) in owners {
        if let Some((name, _)) = everyone.get(&who).filter(|p| !p.0.is_empty()) {
            let p = &mut out.places[place as usize];
            (p.how, p.who) = (How::Carried, name.clone());
        }
    }
    for (guid, opens, name, place) in loose {
        let place = held.get(&guid).copied().unwrap_or(place);
        for (_, l) in lock_at.iter().filter(|l| l.0.0 == opens) {
            let keys = &mut out.locks[*l as usize].keys;
            let same = |k: &(String, u32)| {
                let (a, b) = (&out.places[k.1 as usize], &out.places[place as usize]);
                (a.how, &a.who, &a.area, a.at) == (b.how, &b.who, &b.area, b.at)
            };
            if !keys.iter().any(same) {
                keys.push((name.clone(), place));
            }
        }
    }
    for (who, table, file) in stock {
        let (act, _) = goal(&file);
        let Some((name, _)) = everyone.get(&who).filter(|p| !p.0.is_empty()) else { continue };
        out.places.push(Place { how: How::Sold, who: name.clone(), act, area: String::new(), at: None, event: true, roams: false, script: stem(&file).to_string(), quest: String::new(), map: None, lock: None });
        let place = out.places.len() as u32 - 1;
        // stands where the person does
        if let Some(home) = everyone.get(&who).map(|e| &out.places[e.1 as usize]).filter(|h| !h.roams && h.act == act) {
            let (at, area, map) = (home.at, home.area.clone(), home.map);
            let p = &mut out.places[place as usize];
            (p.at, p.area, p.map) = (at, area, map);
        }
        used.insert(table.clone());
        put(&mut out, &tables.drops(&table, &mut memo, 0), place);
    }
    // fixes for old savegames hand out again what's found elsewhere
    let patch = |f: &str| f.contains("Savegame") || f.contains("Debug");
    given.sort_by_key(|g| patch(&g.1));
    for (template, file) in given {
        let Some(id) = stats_of(&template) else { continue };
        if patch(&file) && out.items.contains_key(&id) {
            continue;
        }
        let (act, name) = goal(&file);
        out.places.push(Place { how: How::Script, who: name, act, area: String::new(), at: None, event: true, roams: false, script: stem(&file).to_string(), quest: String::new(), map: None, lock: None });
        out.items.entry(id).or_default().push(Find { place: out.places.len() as u32 - 1, chance: Some(1.0), from_level: 0, amount: 1.0 });
    }
    // tables no one placed holds: quest rewards say so in their name
    let inner: HashSet<&str> = tables.0.values().flatten().flat_map(|s| &s.entries).filter_map(|e| e.0.strip_prefix("T_")).collect();
    let mut rest: Vec<&String> = tables.0.keys().filter(|t| !used.contains(*t) && !inner.contains(t.as_str()) && !t.starts_with("TEST_")).collect();
    rest.sort();
    for t in rest {
        let act = t.split('_').next().and_then(|r| regions.get(r)).and_then(|a| a.iter().max_by_key(|x| (x.1, x.0))).map_or("", |a| a.0);
        let quest = t.contains("Reward");
        let name = text::words(&t.split_once('_').map_or(t.as_str(), |x| x.1).replace("Reward", "").replace("Quest", ""));
        out.places.push(Place { how: if quest { How::Quest } else { How::Table }, who: name.trim().trim_end_matches(" For").to_string(), act, area: String::new(), at: None, event: false, roams: false, script: String::new(), quest: String::new(), map: None, lock: None });
        let place = out.places.len() as u32 - 1;
        out.by_table.insert(t.clone(), place);
        put(&mut out, &tables.drops(t, &mut memo, 0), place);
    }

    let names: HashMap<&str, &str> = rules.items.iter().map(|i| (i.id.as_str(), i.name.as_str())).collect();
    for (_, src) in w.text_files("Public", "Stats/Generated/ItemCombos", ".txt") {
        for (parts, result) in combos(&src) {
            let mut who: Vec<String> = vec![];
            for p in &parts {
                let any = AFFINITIES.iter().find(|a| p.as_str() == a.0).map(|a| format!("any {}", a.1));
                let n = any.unwrap_or_else(|| names.get(p.as_str()).map_or_else(|| text::words(p), |n| n.to_string()));
                who.push(n);
            }
            out.places.push(Place { how: How::Crafted, who: who.join(" + "), act: "", area: String::new(), at: None, event: false, roams: false, script: String::new(), quest: String::new(), map: None, lock: None });
            out.items.entry(result).or_default().push(Find { place: out.places.len() as u32 - 1, chance: Some(1.0), from_level: 0, amount: 1.0 });
        }
    }
    // how many things each seller has on average, over all their stock
    let mut stock: HashMap<(&str, Option<(i32, i32)>), (f64, Vec<u32>)> = HashMap::new();
    for f in out.items.values().flatten() {
        let p = &out.places[f.place as usize];
        if p.how == How::Sold && p.map.is_some() && !p.who.is_empty() {
            let e = stock.entry((&p.who, p.at)).or_default();
            e.0 += f.chance.unwrap_or(0.0);
            e.1.push(f.place);
        }
    }
    let mut traders: Vec<u32> = stock.into_values().filter(|s| s.0 >= 10.0).filter_map(|s| s.1.into_iter().min()).collect();
    traders.sort();
    out.traders = traders;

    // maps nothing is on: copies, and scraps of a building
    let mut used: Vec<bool> = out.maps.iter().map(|m| !m.waypoints.is_empty() || !m.quests.is_empty()).collect();
    out.places.iter().filter_map(|p| p.map).for_each(|m| used[m as usize] = true);
    let mut moved_to: Vec<u16> = vec![];
    for u in &used {
        moved_to.push(moved_to.last().map_or(0, |l| l + used[moved_to.len() - 1] as u16));
        let _ = u;
    }
    out.places.iter_mut().filter_map(|p| p.map.as_mut()).for_each(|m| *m = moved_to[*m as usize]);
    let mut keep = used.iter();
    out.maps.retain(|_| *keep.next().unwrap());
    out.warnings = w.warnings;
    let names = everyone
        .into_iter()
        .map(|(g, (name, i))| {
            let p = &out.places[i as usize];
            let there = !p.roams;
            (g, Person { name, area: if there { p.area.clone() } else { String::new() }, map: p.map.filter(|_| there), at: p.at.filter(|_| there) })
        })
        .collect();
    Ok((out, Rest { folk, paks, tables, names }))
}

fn put(out: &mut Places, drops: &Drops, place: u32) {
    for (d, (chance, from_level, amount)) in &drops.0 {
        let (from_level, amount) = (*from_level, *amount);
        match d {
            Drop::Item(id) => out.items.entry(id.clone()).or_default().push(Find { place, chance: Some(*chance), from_level, amount }),
            Drop::Category(k) => out.categories.entry(k.clone()).or_default().push(Find { place, chance: None, from_level, amount }),
        }
    }
}

impl Loot {
    /// Takes what a child node of an object or template says it holds.
    pub fn node(&mut self, nodes: &[Node], n: &Node) {
        let parent = n.parent.map_or("", |p| nodes[p].id.as_str());
        let table = || Some(n.get("Object").to_string()).filter(|t| !t.is_empty());
        match (n.id.as_str(), parent) {
            ("InventoryItem", _) | ("TreasureItem", "Treasures") => self.tables.extend(table()),
            ("TreasureItem", "TradeTreasures") => self.trade.extend(table()),
            ("Item", "ItemList") => {
                self.contents.extend(list(n.get("TemplateID"), ';'));
                self.refs.extend(Some(n.get("UUID").to_string()).filter(|u| !u.is_empty()));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables() {
        let mut t = Tables::default();
        t.add("new treasuretable \"Sub\"\nnew subtable \"1,1\"\nobject category \"I_A\",1,0,0,0\nobject category \"I_B\",3,0,0,0\nnew treasuretable \"Main\"\nnew subtable \"-1\"\nobject category \"I_Sure\",1,0\nobject category \"T_Sub\",1,0\nnew subtable \"0,1;2,1\"\nStartLevel \"5\"\nobject category \"I_C\",1,0\nobject category \"Scrolls\",1,0");
        let d = t.drops("Main", &mut HashMap::new(), 0);
        let get = |id: &str| d.0[&Drop::Item(id.into())];
        assert_eq!(get("Sure"), (1.0, 0, 1.0));
        assert!((get("A").0 - 0.25).abs() < 1e-9 && (get("B").0 - 0.75).abs() < 1e-9);
        // half the time two draws from two things
        assert!((get("C").0 - 0.375).abs() < 1e-9 && get("C").1 == 5);
        t.add("new treasuretable \"Often\"\nnew subtable \"10,1\"\nobject category \"T_Sub\",1,0");
        let often = t.drops("Often", &mut HashMap::new(), 0);
        let a = often.0[&Drop::Item("A".into())];
        assert!((a.0 - (1.0 - 0.75f64.powi(10))).abs() < 1e-9 && (a.2 - 2.5).abs() < 1e-9);
        t.add("new treasuretable \"Grows\"\nnew subtable \"2,1\"\nStartLevel \"1\"\nEndLevel \"4\"\nobject category \"I_A\",1,0\nnew subtable \"5,1\"\nStartLevel \"5\"\nEndLevel \"12\"\nobject category \"I_A\",1,0");
        assert_eq!(t.drops("Grows", &mut HashMap::new(), 0).0[&Drop::Item("A".into())], (1.0, 1, 5.0));
        assert!(d.0.contains_key(&Drop::Category("Scrolls".into())));
    }

    #[test]
    fn areas() {
        // a quarter turn around the up axis, moved by 10
        let q = std::f32::consts::FRAC_1_SQRT_2;
        let p = Pose { at: [10.0, 0.0, 0.0], turn: [0.0, q, 0.0, q], scale: 1.0 };
        let v = p.point([0.0, 0.0, 5.0]);
        assert!((v[0] - 15.0).abs() < 1e-4 && v[2].abs() < 1e-4, "{v:?}");
        let b = p.back(v);
        assert!((b[2] - 5.0).abs() < 1e-4);
        let twice = p.then(&p).point([0.0, 0.0, 5.0]);
        let steps = p.point(p.point([0.0, 0.0, 5.0]));
        assert!((0..3).all(|i| (twice[i] - steps[i]).abs() < 1e-4));
        let a = Area { pose: p, extents: None, height: 4.0, points: vec![[-1.0, -6.0], [1.0, -6.0], [1.0, 6.0], [-1.0, 6.0]], name: String::new(), rank: 0 };
        assert!(a.holds([15.0, 1.0, 0.0]) && !a.holds([10.0, 1.0, 5.0]) && !a.holds([15.0, 9.0, 0.0]));
    }

    #[test]
    fn scripts() {
        let line = "PROC_SetCustomTradeTreasure((CHARACTER)S_GLO_Derryth_2b537d2a-14c8-43b3-ab71-d537c925a2a7,\"LOW_Apothecary\");";
        assert_eq!(guids(line).collect::<Vec<_>>(), ["2b537d2a-14c8-43b3-ab71-d537c925a2a7"]);
        assert_eq!(goal("Mods/Gustav/Story/RawFiles/Goals/Act1_DEN_GoblinHunt.txt"), ("Act 1", "DEN Goblin Hunt".into()));
    }
}

#[cfg(test)]
mod map_tests {
    #[test]
    fn real_maps() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let db = crate::db::Db::load(path).unwrap();
        let (p, _) = super::load(path, &db.common, &db.normal).unwrap();
        let mut n = vec![0; p.maps.len()];
        p.places.iter().filter_map(|x| x.map).for_each(|m| n[m as usize] += 1);
        for (i, m) in p.maps.iter().enumerate() {
            println!("map {i} {} | {} | {:?} | floors {} ways {:?} quests {} places {}", m.act, m.name, m.sheet.size, m.floors.len(), m.waypoints.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), m.quests.len(), n[i]);
        }
        let sells: Vec<&str> = p.traders.iter().map(|t| p.places[*t as usize].who.as_str()).collect();
        println!("map traders {} {sells:?}", sells.len());
        assert!(["Arron", "Dammon", "Derryth Bonecloak"].iter().all(|t| sells.contains(t)) && !sells.contains(&"Goblin Tracker"));
        println!("map warnings {:?}", p.warnings);
        for x in p.places.iter().filter(|x| x.map.is_some() && x.at.is_some()) {
            let (m, at) = (&p.maps[x.map.unwrap() as usize], x.at.unwrap());
            assert!((at.0 as f32 - m.sheet.mid[0]).abs() <= m.sheet.size[0] / 2.0 + 1.0, "{} is off {}", x.who, m.name);
        }
        let boots = p.sure("MAG_Infernal_Metal_Boots").next().unwrap();
        let lock = &p.locks[boots.lock.unwrap() as usize];
        assert!(lock.keys.iter().any(|k| p.places[k.1 as usize].who.contains("Gortash")));
        for x in crate::puzzles::PUZZLES {
            let m = p.maps.iter().find(|m| m.name == x.map && m.act == x.act && m.sheet.holds(x.at.0 as f32, x.at.1 as f32));
            assert!(m.is_some(), "{} isn't on {}", x.name, x.map);
            for g in x.guards {
                assert!(p.places.iter().any(|p| p.area == *g), "nothing is in {g}");
            }
        }
        let hope = p.maps.iter().position(|m| m.name == "House of Hope").unwrap();
        assert!(n[hope] > 700 && p.maps[hope].floors.len() == 2, "{} things in the House of Hope", n[hope]);
        assert_eq!(p.maps.iter().filter(|m| m.name == "Cazador's Dungeon").count(), 1);
        let w = p.maps.iter().find(|m| m.waypoints.iter().any(|w| w.0.contains("Emerald Grove"))).unwrap();
        assert_eq!(w.sheet.image, "cd38741a8c98fdcca943ac9fa9bf6e64");
    }
}
