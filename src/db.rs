//! Everything the app shows, put together from the paks.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::pak::Paks;
use crate::places::Places;
use crate::stats::Stats;
use crate::text::{self, LevelMaps};
use crate::texture;
use crate::tree::{self, Node};

/// In the order the game loads them: a later one can change an earlier one.
pub const MODULES: [&str; 5] = ["Shared", "SharedDev", "Gustav", "GustavDev", "GustavX"];
/// Loaded on top of those in Honour mode.
const HONOUR: [&str; 2] = ["Honour", "HonourX"];
const ABILITIES: [&str; 7] = ["", "Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"];

/// What something holds. Tables are treasure table names, contents are item templates.
#[derive(Clone, Default)]
pub struct Loot {
    pub tables: Vec<String>,
    pub trade: Vec<String>,
    pub contents: Vec<String>,
    /// objects of the level it holds
    pub refs: Vec<String>,
    pub equipment: String,
}

#[derive(Clone, Default)]
pub struct Template {
    pub name: String,
    text: String,
    pub icon: String,
    pub stats: String,
    pub kind: String,
    parent: String,
    pub level: String,
    /// "Master of the House"
    pub title: String,
    pub race: String,
    loot: Loot,
    /// ids of the statuses and spells it's used for
    pub uses: Vec<String>,
    /// the spell for when it's smashed or thrown
    breaks: String,
    /// which key opens it, or which locks it opens
    pub key: String,
    /// how hard it is to pick
    pub lock: String,
    /// "1" for keys
    pub is_key: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    VeryRare,
    Legendary,
}

impl Rarity {
    pub const ALL: [Rarity; 5] = [Rarity::Common, Rarity::Uncommon, Rarity::Rare, Rarity::VeryRare, Rarity::Legendary];
    pub fn label(self) -> &'static str {
        match self {
            Rarity::VeryRare => "Very rare",
            Rarity::Common => "Common",
            Rarity::Uncommon => "Uncommon",
            Rarity::Rare => "Rare",
            Rarity::Legendary => "Legendary",
        }
    }
    fn parse(s: &str) -> Rarity {
        match s {
            "Uncommon" => Rarity::Uncommon,
            "Rare" => Rarity::Rare,
            "VeryRare" => Rarity::VeryRare,
            "Legendary" => Rarity::Legendary,
            _ => Rarity::Common,
        }
    }
}

pub struct Weapon {
    pub damage: String,
    /// both hands, for versatile weapons
    pub versatile: String,
    pub damage_type: String,
    pub enchantment: i32,
    /// "1d6", "Fire"
    pub extra: Vec<(String, String)>,
    pub range: f64,
    pub finesse: bool,
    pub ranged: bool,
}

pub struct Item {
    pub id: String,
    /// "Weapon", "Armor" or "Object"
    pub kind: &'static str,
    pub name: String,
    pub text: String,
    pub icon: String,
    pub rarity: Rarity,
    /// what the list filters by: Longswords, Body armour, Ring...
    pub group: String,
    pub properties: Vec<String>,
    pub proficiency: Vec<String>,
    pub weight: f64,
    /// loot tables can ask for anything of a category
    pub category: String,
    pub weapon: Option<Weapon>,
    /// "16 + Dexterity (max 2)"
    pub ac: String,
    pub base_ac: i32,
    pub boosts: Vec<String>,
    pub passives: Vec<String>,
    pub spells: Vec<String>,
    /// what using it does: (name, text)
    pub uses: Vec<(String, String)>,
    /// "Bonus action"
    pub use_cost: String,
    /// status given while worn
    pub statuses: Vec<String>,
    /// a stand-in or test version that no item in the game world points at
    pub spare: bool,
}

pub struct Cast {
    pub level: u32,
    pub damage: Vec<String>,
    pub targets: String,
}

pub struct Spell {
    pub id: String,
    pub name: String,
    pub text: String,
    pub icon: String,
    pub level: u32,
    pub school: String,
    pub cost: String,
    pub cooldown: String,
    pub range: String,
    pub area: String,
    pub damage: Vec<String>,
    /// "3 projectiles"
    pub targets: String,
    /// "Dexterity saving throw", "Ranged spell attack"
    pub roll: String,
    pub on_save: String,
    pub concentration: bool,
    pub ritual: bool,
    pub parts: String,
    pub upcast: Vec<Cast>,
    pub upcast_text: String,
    /// for spells that open a menu of versions
    pub versions: Vec<String>,
    /// (class, class level it opens up at)
    pub classes: Vec<(String, u32)>,
}

#[derive(Clone)]
pub struct Creature {
    pub id: String,
    pub name: String,
    /// no name in the templates, so the list shows the internal one
    pub unnamed: bool,
    pub icon: String,
    pub hp: i32,
    /// percent on Explorer and Tactician/Honour
    pub hp_easy: i32,
    pub hp_hard: i32,
    pub level: String,
    pub armor: String,
    pub armor_type: String,
    pub abilities: [i32; 6],
    pub resources: String,
    /// "Fire", "Immune"
    pub resistances: Vec<(String, String)>,
    pub boosts: Vec<String>,
    pub immunities: Vec<String>,
    pub passives: Vec<String>,
    /// ("Tactician", status) beyond the plain HP change
    pub difficulty: Vec<(&'static str, String)>,
}

pub struct Named {
    pub name: String,
    pub text: String,
    pub icon: String,
}

/// Item, spell, creature and passive data for one ruleset.
pub struct Rules {
    pub stats: Stats,
    pub items: Vec<Item>,
    pub spells: Vec<Spell>,
    pub creatures: Vec<Creature>,
    pub item_at: HashMap<String, usize>,
    pub spell_at: HashMap<String, usize>,
}

#[derive(Default)]
pub struct Level {
    pub level: u32,
    pub passives: Vec<String>,
    pub removed: Vec<String>,
    pub boosts: Vec<String>,
    /// (what the player gets to do, spells or passives to pick from)
    pub picks: Vec<(String, Vec<String>)>,
    pub feat: bool,
    pub subclass: bool,
}

pub struct Class {
    pub name: String,
    pub text: String,
    pub hp: (i32, i32),
    pub ability: String,
    pub casting: String,
    pub levels: Vec<Level>,
    pub subclasses: Vec<Class>,
}

pub struct Feat {
    pub name: String,
    pub text: String,
    pub passives: Vec<String>,
    pub picks: Vec<(String, Vec<String>)>,
}

/// A cut-out of an icon sheet.
#[derive(Clone, Copy)]
pub struct Icon {
    pub sheet: usize,
    pub uv: [f32; 4],
}

pub struct Db {
    pub normal: Arc<Rules>,
    pub honour: Arc<Rules>,
    pub classes: Vec<Class>,
    pub feats: Vec<Feat>,
    pub icons: HashMap<String, Icon>,
    /// decoded icon sheets, taken by the UI when it uploads them
    pub sheets: Vec<texture::Level>,
    pub warnings: Vec<String>,
    pub common: Arc<Common>,
    /// comes in after the rest
    pub places: Option<Places>,
    pub quests: Option<crate::quests::Quests>,
}

/// The Data folder, whether `p` is the game folder, Data itself or bin.
pub fn data_folder(p: &Path) -> Option<PathBuf> {
    [p.join("Data"), p.to_path_buf(), p.join("..").join("Data")].into_iter().find(|d| d.join("Shared.pak").is_file() && d.join("Gustav.pak").is_file())
}

pub fn list(s: &str, sep: char) -> Vec<String> {
    s.split(sep).map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect()
}

fn num(s: &str) -> f64 {
    s.trim().parse().unwrap_or(0.0)
}

/// Text by the "handle;version" form the stats files use.
pub fn lookup(texts: &HashMap<String, String>, handle: &str) -> String {
    texts.get(handle.split(';').next().unwrap_or_default()).cloned().unwrap_or_default()
}

struct Source<'a> {
    paks: &'a Paks,
    warnings: Vec<String>,
}

impl Source<'_> {
    /// Nodes of every `Public/<module>/<folder>` file, in load order.
    fn nodes(&mut self, folder: &str) -> Vec<Vec<Node>> {
        let mut out = vec![];
        for m in MODULES {
            for name in self.paks.list(&format!("Public/{m}/{folder}"), "") {
                let read = if name.ends_with(".lsx") {
                    self.paks.text(name).and_then(|s| tree::lsx(&s))
                } else if name.ends_with(".lsf") {
                    self.paks.read(name).and_then(|b| tree::lsf(&b))
                } else {
                    continue;
                };
                match read {
                    Ok(n) => out.push(n),
                    Err(e) => self.warnings.push(format!("{name}: {e}")),
                }
            }
        }
        out
    }

    /// Nodes called `id` by their `key`, a later module's version replacing an earlier one's.
    fn table(&mut self, folder: &str, id: &str, key: &str) -> Vec<Node> {
        let mut at: HashMap<String, usize> = HashMap::new();
        let mut out: Vec<Node> = vec![];
        for n in self.nodes(folder).into_iter().flatten().filter(|n| n.id == id) {
            let k = n.get(key).to_string();
            match at.get(&k) {
                Some(i) => out[*i] = n,
                None => {
                    at.insert(k, out.len());
                    out.push(n);
                }
            }
        }
        out
    }

    fn stats(&mut self, honour: bool) -> Stats {
        let mut s = Stats::default();
        for m in MODULES.iter().chain(if honour { &HONOUR[..] } else { &[] }) {
            for name in self.paks.list(&format!("Public/{m}/Stats/Generated/Data/"), ".txt") {
                match self.paks.text(name) {
                    Ok(t) => s.add(&t),
                    Err(e) => self.warnings.push(e),
                }
            }
        }
        s
    }
}

/// Shared by both rulesets.
pub struct Origin {
    pub name: String,
    pub text: String,
    pub race: String,
    pub class: String,
    pub background: String,
    pub icon: String,
}

pub struct Common {
    pub texts: HashMap<String, String>,
    pub maps: LevelMaps,
    pub templates: HashMap<String, Template>,
    /// level piece template -> its level
    pub sublevels: HashMap<String, String>,
    /// stats entry -> templates made for it
    by_stats: HashMap<String, Vec<String>>,
    /// guid -> text, for "additional damage per level" lines
    extra: HashMap<String, String>,
    /// race guid -> name
    pub races: HashMap<String, String>,
    /// the characters you can play as
    pub origins: Vec<Origin>,
    /// spell -> classes
    taught: HashMap<String, Vec<(String, u32)>>,
}

impl Common {
    /// A template field, from its parent if it has none itself.
    pub fn field(&self, id: &str, f: impl Fn(&Template) -> &String) -> String {
        let mut at = id;
        for _ in 0..20 {
            let Some(t) = self.templates.get(at) else { break };
            if !f(t).is_empty() {
                return f(t).clone();
            }
            at = &t.parent;
        }
        String::new()
    }
    /// What an object holds: its own list, or its template's.
    pub fn loot(&self, id: &str, own: &Loot) -> Loot {
        let mut out = own.clone();
        let mut at = id;
        for _ in 0..20 {
            let Some(t) = self.templates.get(at) else { break };
            for (a, b) in [(&mut out.tables, &t.loot.tables), (&mut out.trade, &t.loot.trade), (&mut out.contents, &t.loot.contents)] {
                if a.is_empty() {
                    a.clone_from(b);
                }
            }
            if out.equipment.is_empty() {
                out.equipment.clone_from(&t.loot.equipment);
            }
            at = &t.parent;
        }
        out
    }
    pub fn say(&self, handle: &str, args: &str) -> String {
        text::describe(&lookup(&self.texts, handle), args, &self.maps)
    }
}

impl Db {
    pub fn load(folder: &Path) -> Result<Db, String> {
        let data = data_folder(folder).ok_or("That doesn't look like Baldur's Gate 3. Pick the folder that has Data and bin in it.")?;
        let paks = Paks::open(&data)?;
        let mut src = Source { paks: &paks, warnings: vec![] };

        let texts = tree::loca(&paks.read("Localization/English/english.loca")?)?;

        let mut maps = LevelMaps::new();
        for n in src.table("Levelmaps/LevelMapValues", "LevelMapSeries", "UUID") {
            let v = (1..=12).filter_map(|l| Some((l, n.attrs.get(&format!("Level{l}"))?.clone()))).collect();
            maps.insert(n.get("Name").to_string(), v);
        }

        let mut templates = HashMap::new();
        let mut sublevels = HashMap::new();
        for nodes in src.nodes("RootTemplates/") {
            let mut loot: HashMap<usize, Loot> = HashMap::new();
            for n in nodes.iter().filter(|n| matches!(n.id.as_str(), "InventoryItem" | "TreasureItem" | "Item")) {
                // up to the template it belongs to
                let top = std::iter::successors(n.parent, |p| nodes[*p].parent).find(|p| nodes[*p].id == "GameObjects");
                if let Some(top) = top {
                    loot.entry(top).or_default().node(&nodes, n);
                }
            }
            // what using it does: a status or a spell
            let mut uses: HashMap<usize, Vec<String>> = HashMap::new();
            let mut breaks: HashMap<usize, String> = HashMap::new();
            for n in nodes.iter().filter(|n| n.id == "Parameter" && n.get("MapKey") == "ProjectileSpell") {
                // what a bomb does when it breaks
                if let Some(top) = std::iter::successors(n.parent, |p| nodes[*p].parent).find(|p| nodes[*p].id == "GameObjects") {
                    breaks.insert(top, n.get("Value").to_string());
                }
            }
            for n in nodes.iter().filter(|n| n.id == "Attributes") {
                let up = || std::iter::successors(n.parent, |p| nodes[*p].parent);
                if !up().any(|p| nodes[p].id == "OnUsePeaceActions") {
                    continue;
                }
                if let Some(top) = up().find(|p| nodes[*p].id == "GameObjects") {
                    let v = uses.entry(top).or_default();
                    v.extend(["StatsId", "SpellId", "SkillID"].map(|k| n.get(k)).into_iter().filter(|x| !x.is_empty()).map(String::from));
                }
            }
            for (i, n) in nodes.iter().enumerate().filter(|(_, n)| n.id == "GameObjects") {
                let g = |k: &str| n.get(k).to_string();
                if n.get("Type") == "LevelTemplate" {
                    sublevels.insert(g("MapKey"), g("SubLevelName"));
                }
                if !matches!(n.get("Type"), "item" | "character") {
                    continue;
                }
                templates.insert(
                    g("MapKey"),
                    Template {
                        name: g("DisplayName"),
                        text: g("Description"),
                        icon: g("Icon"),
                        stats: g("Stats"),
                        kind: g("Type"),
                        parent: g("ParentTemplateId"),
                        level: g("LevelOverride"),
                        title: g("Title"),
                        race: g("Race"),
                        key: g("Key"),
                        lock: g("LockDifficultyClassID"),
                        is_key: g("IsKey"),
                        uses: uses.remove(&i).unwrap_or_default(),
                        breaks: breaks.remove(&i).unwrap_or_default(),
                        loot: Loot { equipment: g("Equipment"), ..loot.remove(&i).unwrap_or_default() },
                    },
                );
            }
        }
        let mut by_stats: HashMap<String, Vec<String>> = HashMap::new();
        for (id, t) in &templates {
            if !t.stats.is_empty() {
                by_stats.entry(t.stats.clone()).or_default().push(id.clone());
            }
        }
        by_stats.values_mut().for_each(|v| v.sort());

        let mut extra = HashMap::new();
        for n in src.nodes("TooltipExtras/").into_iter().flatten() {
            if let Some(h) = n.attrs.values().find(|v| texts.contains_key(*v)) {
                extra.insert(n.get("UUID").to_string(), h.clone());
            }
        }

        let named = |src: &mut Source, folder: &str, id: &str| -> HashMap<String, String> { src.table(folder, id, "UUID").iter().map(|n| (n.get("UUID").to_string(), lookup(&texts, n.get("DisplayName")).to_string())).collect() };
        // "Humanoid" and the like say nothing about anyone
        let mut races = named(&mut src, "Races/", "Race");
        races.retain(|_, n| !matches!(n.as_str(), "" | "Humanoid"));
        let (classes, backgrounds) = (named(&mut src, "ClassDescriptions/", "ClassDescription"), named(&mut src, "Backgrounds/", "Background"));
        let mut origins: Vec<Origin> = vec![];
        for n in src.table("Origins/", "Origin", "UUID").iter().filter(|n| n.get("IsHenchman") != "true" && n.get("IsHenchman") != "1" && !n.get("GlobalTemplate").is_empty()) {
            let of = |m: &HashMap<String, String>, k: &str| m.get(n.get(k)).cloned().unwrap_or_default();
            origins.push(Origin {
                name: lookup(&texts, n.get("DisplayName")).to_string(),
                text: lookup(&texts, n.get("Description")).to_string(),
                race: of(&races, "RaceUUID"),
                class: of(&classes, "ClassUUID"),
                background: of(&backgrounds, "BackgroundUUID"),
                icon: String::new(),
            });
            let mut at = n.get("GlobalTemplate");
            while let Some(t) = templates.get(at) {
                if !t.icon.is_empty() {
                    origins.last_mut().expect("just added").icon.clone_from(&t.icon);
                    break;
                }
                at = &t.parent;
            }
        }

        let mut common = Common { texts, maps, templates, sublevels, by_stats, extra, races, origins, taught: HashMap::new() };
        let (classes, feats) = progressions(&mut src, &mut common);

        let mut build = |honour: bool| rules(src.stats(honour), &common);
        let (normal, honour) = (build(false), build(true));
        if normal.items.is_empty() || normal.spells.is_empty() {
            return Err("The game's files opened, but no items or spells were found in them.".into());
        }

        let (icons, sheets) = icons(&mut src);
        let warnings = src.warnings;
        Ok(Db { normal: Arc::new(normal), honour: Arc::new(honour), classes, feats, icons, sheets, warnings, common: Arc::new(common), places: None, quests: None })
    }

    pub fn rules(&self, honour: bool) -> &Rules {
        if honour { &self.honour } else { &self.normal }
    }

    /// Adds the level data, and the names it has for creatures whose templates have none.
    pub fn add_places(&mut self, mut places: Places) {
        self.warnings.append(&mut places.warnings);
        for r in [&mut self.normal, &mut self.honour] {
            // the thread that read the places has let go of these by now
            let Some(r) = Arc::get_mut(r) else { continue };
            let mut named: HashMap<&str, Vec<(&str, &str, &str)>> = HashMap::new();
            for (id, all) in &places.people {
                for (name, icon, level, _) in all {
                    let v = named.entry(id).or_default();
                    if !v.iter().any(|x| x.0 == name) {
                        v.push((name, icon, level));
                    }
                }
            }
            let mut out: Vec<Creature> = vec![];
            let mut had: HashSet<(String, String)> = r.creatures.iter().filter(|c| !c.unnamed).map(|c| (c.id.clone(), c.name.clone())).collect();
            for c in r.creatures.drain(..) {
                for (name, icon, level) in named.get(c.id.as_str()).into_iter().flatten() {
                    if had.insert((c.id.clone(), name.to_string())) {
                        out.push(Creature { name: name.to_string(), icon: icon.to_string(), level: level.to_string(), unnamed: false, ..c.clone() });
                    }
                }
                if !(c.unnamed && named.contains_key(c.id.as_str())) {
                    out.push(c);
                }
            }
            sort_creatures(&mut out);
            r.creatures = out;
        }
        self.places = Some(places);
    }

    fn named(&self, r: &Rules, kind: &str, id: &str) -> Option<Named> {
        r.stats.find(kind, id)?;
        let g = |k: &str| r.stats.get(kind, id, k);
        let say = |k: &str, args: &str| self.common.say(g(k), g(args));
        Some(Named { name: say("DisplayName", ""), text: say("Description", "DescriptionParams"), icon: g("Icon").to_string() })
    }

    /// None when the game doesn't have it or hides it from players.
    pub fn passive(&self, r: &Rules, id: &str) -> Option<Named> {
        let hidden = r.stats.get("PassiveData", id, "Properties").split(';').any(|p| p.trim() == "IsHidden");
        self.named(r, "PassiveData", id).filter(|n| !n.name.is_empty() && !hidden)
    }

    pub fn status(&self, r: &Rules, id: &str) -> Option<Named> {
        self.named(r, "StatusData", id).filter(|n| !n.name.is_empty() && !n.text.is_empty())
    }

    /// Fields Honour mode changes: (field, normal, honour).
    pub fn honour_changes(&self, kind: &str, id: &str) -> Vec<(String, String, String)> {
        let (a, b) = (self.normal.stats.all(kind, id), self.honour.stats.all(kind, id));
        let keys: HashSet<&str> = a.keys().chain(b.keys()).copied().collect();
        let mut out: Vec<_> = keys
            .into_iter()
            .map(|k| (k.to_string(), a.get(k).copied().unwrap_or("").to_string(), b.get(k).copied().unwrap_or("").to_string()))
            .filter(|(_, x, y)| x != y)
            .collect();
        out.sort();
        out
    }
}

// alphabetical, because the goblins unionised
fn sort_creatures(v: &mut [Creature]) {
    v.sort_by(|a, b| a.unnamed.cmp(&b.unnamed).then(a.name.cmp(&b.name)).then(a.id.cmp(&b.id)));
}

fn rules(stats: Stats, c: &Common) -> Rules {
    let mut items: Vec<Item> = ["Weapon", "Armor", "Object"].into_iter().flat_map(|k| items_of(&stats, c, k)).collect();
    items.sort_by(|a, b| a.name.cmp(&b.name).then(a.spare.cmp(&b.spare)).then(a.id.len().cmp(&b.id.len())).then(a.id.cmp(&b.id)));
    // copies that look exactly the same to a player: keep one
    let mut seen = HashSet::new();
    for i in &mut items {
        let damage = i.weapon.as_ref().map(|w| (w.damage.clone(), w.damage_type.clone()));
        if !i.spare && !seen.insert((i.name.clone(), i.text.clone(), i.rarity, i.group.clone(), damage, i.ac.clone(), i.boosts.clone(), i.passives.clone(), i.spells.clone())) {
            i.spare = true;
        }
    }
    let mut spells = spells(&stats, c);
    spells.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    let mut creatures = creatures(&stats, c);
    sort_creatures(&mut creatures);
    let item_at = items.iter().enumerate().map(|(i, x)| (x.id.clone(), i)).collect();
    let spell_at = spells.iter().enumerate().map(|(i, x)| (x.id.clone(), i)).collect();
    Rules { stats, items, spells, creatures, item_at, spell_at }
}

/// The spell inside "UnlockSpell(Target_X, ...)".
// some items teach you spells. some spells teach you regret
fn unlocked(boosts: &str) -> Vec<String> {
    text::split(boosts, ';')
        .into_iter()
        .filter_map(|b| match text::call(b) {
            Some(("UnlockSpell", a)) => a.first().map(|s| s.to_string()),
            _ => None,
        })
        .collect()
}

fn items_of(stats: &Stats, c: &Common, kind: &'static str) -> Vec<Item> {
    let mut out = vec![];
    for id in stats.names(kind) {
        let g = |k: &str| stats.get(kind, id, k);
        if id.starts_with('_') {
            continue;
        }
        // its own template, else one made for it, else the one it inherits
        let root = g("RootTemplate");
        let made = c.by_stats.get(id).and_then(|v| v.iter().find(|t| c.templates[*t].kind == "item"));
        let template = match made {
            Some(m) if c.templates.get(root).is_none_or(|t| t.stats != id) && !stats.own(kind, id, "RootTemplate") => m,
            _ => root,
        };
        let Some(t) = c.templates.get(template) else { continue };
        let name = c.say(&c.field(template, |t| &t.name), "");
        if name.is_empty() {
            continue;
        }
        let spare = (t.stats != id && !t.stats.is_empty() && stats.find(kind, &t.stats).is_some()) || id.contains("DEBUG") || id.ends_with("_REF");

        let all = [g("DefaultBoosts"), g("Boosts"), g("BoostsOnEquipMainHand"), g("BoostsOnEquipOffHand")];
        let mut spells: Vec<String> = vec![];
        let mut boosts: Vec<String> = vec![];
        // an object's own boosts are about being hit or thrown, not something you get
        for b in all.iter().filter(|_| kind != "Object").flat_map(|a| text::split(a, ';')) {
            if let Some(("UnlockSpell", _)) = text::call(b) {
                continue;
            }
            if let Some(line) = text::boost(b, &c.maps)
                && !boosts.contains(&line)
            {
                boosts.push(line);
            }
        }
        for s in all.iter().flat_map(|a| unlocked(a)) {
            if !spells.contains(&s) {
                spells.push(s);
            }
        }
        let mut passives = vec![];
        for p in ["PassivesOnEquip", "PassivesMainHand", "PassivesOffHand"].iter().flat_map(|k| list(g(k), ';')) {
            if !passives.contains(&p) {
                passives.push(p);
            }
        }

        let mut uses: Vec<(String, String)> = vec![];
        let mut ids = std::iter::successors(Some(template), |t| c.templates.get(*t).map(|t| t.parent.as_str()).filter(|p| !p.is_empty())).take(20).filter_map(|t| c.templates.get(t)).map(|t| &t.uses).find(|u| !u.is_empty()).cloned().unwrap_or_default();
        let thrown = matches!(g("ItemUseType"), "Grenade" | "Throwable") || ["Throwable", "Grenade"].iter().any(|x| g("ObjectCategory").contains(x));
        if ids.is_empty() && thrown {
            ids.push(c.field(template, |t| &t.breaks));
        }
        for u in &ids {
            let Some(kind) = ["StatusData", "SpellData"].into_iter().find(|k| stats.find(k, u).is_some()) else { continue };
            let s = |k: &str| stats.get(kind, u, k);
            let mut text = c.say(s("Description"), s("DescriptionParams"));
            let calls = |k: &str| -> Vec<String> { text::split(s(k), ';').into_iter().map(String::from).collect() };
            for f in calls("OnApplyFunctors") {
                if let Some(("RegainHitPoints", a)) = text::call(&f) {
                    let heal = if a[0] == "MaxHP" { "Heals to full".to_string() } else { format!("Heals {} HP", text::formula(a[0], &c.maps)) };
                    text = [heal, text].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(". ");
                }
            }
            for f in calls("TooltipDamageList") {
                if let Some(("DealDamage", a)) = text::call(&f)
                    && a.len() > 1
                    && !a[0].contains("Weapon")
                {
                    text.push_str(&format!(" {} {} damage.", text::formula(a[0], &c.maps), text::words(a[1])));
                }
            }
            if kind == "SpellData" && !spells.contains(u) && !text.is_empty() && !thrown {
                spells.push(u.clone());
            }
            let text = text.trim().to_string();
            if !text.is_empty() && !uses.iter().any(|x| x.1 == text) {
                uses.push((c.say(s("DisplayName"), ""), text));
            }
        }
        if uses.is_empty() {
            uses.extend(Some(g("SupplyValue")).filter(|v| !v.is_empty() && *v != "0").map(|v| (String::new(), format!("Worth {v} camp supplies at a long rest"))));
        }
        let use_cost = if uses.is_empty() { String::new() } else { text::cost(g("UseCosts")) };

        let properties: Vec<String> = list(g("Weapon Properties"), ';');
        let has = |p: &str| properties.iter().any(|x| x == p);
        let weapon = (kind == "Weapon" && !g("Damage").is_empty()).then(|| {
            let (mut enchantment, mut extra) = (0, vec![]);
            for b in all.iter().flat_map(|a| text::split(a, ';')) {
                match text::call(b) {
                    Some(("WeaponEnchantment", a)) => enchantment += a[0].parse().unwrap_or(0),
                    Some(("WeaponDamage", a)) => extra.push((text::formula(a[0], &c.maps), text::words(a.get(1).unwrap_or(&g("Damage Type"))))),
                    _ => {}
                }
            }
            Weapon {
                damage: g("Damage").to_string(),
                versatile: if has("Versatile") { g("VersatileDamage").to_string() } else { String::new() },
                damage_type: g("Damage Type").to_string(),
                enchantment,
                extra,
                range: num(g("WeaponRange")) / 100.0,
                finesse: has("Finesse"),
                ranged: g("Slot").starts_with("Ranged"),
            }
        });

        let shield = g("Shield") == "Yes";
        let base_ac = if kind == "Armor" { num(g("ArmorClass")) as i32 } else { 0 };
        let ac = match (base_ac, g("Slot"), g("Armor Class Ability"), g("Ability Modifier Cap")) {
            (0, ..) => String::new(),
            (n, "Breast" | "VanityBody", a, cap) if a != "None" && !a.is_empty() => {
                format!("{n} + {a}{}", if cap.is_empty() { String::new() } else { format!(" (max {cap})") })
            }
            (n, "Breast" | "VanityBody", ..) => n.to_string(),
            (n, ..) => format!("+{n}"),
        };
        let proficiency = list(g("Proficiency Group"), ';');
        let category = g("ObjectCategory");
        let group = match (kind, g("Slot")) {
            ("Weapon", _) => proficiency.first().map_or("Other weapons".into(), |p| text::words(p)),
            ("Armor", _) if shield => "Shields".into(),
            ("Armor", "Breast") => match proficiency.first() {
                Some(p) => text::words(p),
                None => "Clothing".into(),
            },
            ("Armor", "VanityBody" | "VanityBoots" | "Underwear") => "Camp clothes".into(),
            ("Armor", "MusicalInstrument") => "Instruments".into(),
            ("Armor", "Melee Offhand Weapon") => "Off-hand".into(),
            ("Armor", "") => "Other wearables".into(),
            ("Armor", s) => s.to_string(),
            _ if category.contains("Potion") || g("ItemUseType") == "Potion" => "Potions".into(),
            _ if category.contains("Scroll") => "Scrolls".into(),
            _ if category.contains("Arrow") || g("ItemUseType") == "Arrow" => "Arrows".into(),
            _ if category.contains("Dye") => "Dyes".into(),
            _ if category.contains("Book") => "Books".into(),
            _ if matches!(g("ItemUseType"), "Grenade" | "Throwable") || category.contains("Throwable") || category.contains("Grenade") => "Throwables".into(),
            _ if category.contains("Food") || category.contains("Drink") || category.contains("Meat") => "Food and drink".into(),
            _ => "Everything else".into(),
        };
        out.push(Item {
            id: id.to_string(),
            kind,
            name,
            text: c.say(&c.field(template, |t| &t.text), ""),
            icon: c.field(template, |t| &t.icon),
            rarity: Rarity::parse(g("Rarity")),
            group,
            properties: properties.iter().map(|p| text::words(p)).collect(),
            proficiency: proficiency.iter().map(|p| text::words(p)).collect(),
            weight: num(g("Weight")),
            category: category.to_string(),
            weapon,
            ac,
            base_ac,
            boosts,
            passives,
            spells,
            uses,
            use_cost,
            statuses: list(g("StatusOnEquip"), ';'),
            spare,
        });
    }
    out
}

fn roll(s: &str) -> String {
    if let Some(i) = s.find("SavingThrow(Ability.") {
        let rest = &s[i + "SavingThrow(Ability.".len()..];
        let ability: String = rest.chars().take_while(|c| c.is_alphabetic()).collect();
        let dc: String = rest[ability.len()..].trim_start_matches([',', ' ']).chars().take_while(char::is_ascii_digit).collect();
        return if dc.is_empty() { format!("{ability} saving throw") } else { format!("{ability} saving throw, DC {dc}") };
    }
    if let Some(i) = s.find("AttackType.") {
        let kind: String = s[i + 11..].chars().take_while(|c| c.is_alphabetic()).collect();
        let w = text::words(&kind).to_lowercase();
        let mut c = w.chars();
        return c.next().map_or(String::new(), |first| first.to_uppercase().collect::<String>() + c.as_str());
    }
    String::new()
}

fn distance(s: &str) -> String {
    match s {
        "" => String::new(),
        "MeleeMainWeaponRange" | "RangedMainWeaponRange" => "Weapon range".into(),
        s if s.parse::<f64>().is_ok() => if num(s) > 0.0 { format!("{} m", num(s)) } else { String::new() },
        s => text::words(s),
    }
}

fn spells(stats: &Stats, c: &Common) -> Vec<Spell> {
    const K: &str = "SpellData";
    let mut higher: HashMap<&str, Vec<(u32, &str)>> = HashMap::new();
    for id in stats.names(K) {
        // set on the entry itself: something built on an upcast spell isn't one more upcast
        let (root, power) = (stats.get(K, id, "RootSpellID"), num(stats.get(K, id, "PowerLevel")) as u32);
        if !root.is_empty() && root != id && power > 0 && stats.own(K, id, "PowerLevel") {
            higher.entry(root).or_default().push((power, id));
        }
    }
    let mut out = vec![];
    for id in stats.names(K) {
        let g = |k: &str| stats.get(K, id, k);
        let name = c.say(g("DisplayName"), "");
        let root = g("RootSpellID");
        let upcast = !root.is_empty() && root != id && stats.own(K, id, "PowerLevel");
        if id.starts_with('_') || name.is_empty() || upcast {
            continue;
        }
        let damage = |id: &str| -> Vec<String> { text::params(stats.get(K, id, "TooltipDamageList"), &c.maps) };
        let targets = |id: &str| -> String {
            [("AmountOfTargets", "target"), ("ProjectileCount", "projectile")]
                .into_iter()
                .find_map(|(k, w)| {
                    let v = stats.get(K, id, k);
                    (!v.is_empty() && v != "1").then(|| format!("{} {w}s", text::formula(v, &c.maps)))
                })
                .unwrap_or_default()
        };
        let mut casts: Vec<Cast> = higher.get(id).into_iter().flatten().map(|(level, id)| Cast { level: *level, damage: damage(id), targets: targets(id) }).collect();
        // the files go up to 9, but level 6 slots are the highest a player gets
        casts.retain(|u| u.level <= 6);
        casts.sort_by_key(|u| u.level);
        casts.dedup_by_key(|u| u.level);
        let flags = list(g("SpellFlags"), ';');
        let flag = |f: &str| flags.iter().any(|x| x == f);
        let size = |k: &str| num(g(k));
        let area = match g("SpellType") {
            "Zone" => match (size("Range"), size("Angle"), size("Base")) {
                (r, _, b) if g("Shape") == "Square" && r > 0.0 => format!("{r} m x {b} m line"),
                (r, a, _) if r > 0.0 => format!("{r} m cone, {a}°"),
                _ => String::new(),
            },
            _ => {
                let r = size("AreaRadius").max(size("ExplodeRadius"));
                if r > 0.0 { format!("{r} m radius") } else { String::new() }
            }
        };
        let mut parts = vec![];
        if flag("HasVerbalComponent") {
            parts.push("verbal");
        }
        if flag("HasSomaticComponent") {
            parts.push("somatic");
        }
        let extra = |k: &str, args: &str| c.extra.get(g(k)).map(|h| c.say(h, g(args))).unwrap_or_default();
        let save = g("TooltipAttackSave");
        out.push(Spell {
            id: id.to_string(),
            name,
            text: c.say(g("Description"), g("DescriptionParams")),
            icon: g("Icon").to_string(),
            level: num(g("Level")) as u32,
            school: if g("SpellSchool") == "None" { String::new() } else { g("SpellSchool").to_string() },
            cost: text::cost(g("UseCosts")),
            cooldown: text::cooldown(g("Cooldown")),
            range: distance(g("TargetRadius")),
            area,
            damage: damage(id),
            targets: targets(id),
            roll: match roll(g("SpellRoll")) {
                r if !r.is_empty() => r,
                _ if ABILITIES[1..].contains(&save) => format!("{save} saving throw"),
                _ => roll(&format!("AttackType.{save}")),
            }
            .trim()
            .to_string(),
            on_save: extra("TooltipOnSave", ""),
            concentration: flag("IsConcentration"),
            ritual: !g("RitualCosts").is_empty(),
            parts: parts.join(", "),
            upcast: casts,
            upcast_text: extra("TooltipUpcastDescription", "TooltipUpcastDescriptionParams"),
            versions: list(g("ContainerSpells"), ';'),
            classes: c.taught.get(id).cloned().unwrap_or_default(),
        });
    }
    out
}

fn creatures(stats: &Stats, c: &Common) -> Vec<Creature> {
    const K: &str = "Character";
    let mut out = vec![];
    for id in stats.names(K) {
        if id.starts_with('_') {
            continue;
        }
        let g = |k: &str| stats.get(K, id, k);
        // the same stats can be used by creatures with different names
        let mut seen: Vec<(String, String, String)> = vec![];
        for t in c.by_stats.get(id).into_iter().flatten().filter(|t| c.templates[*t].kind == "character") {
            let name = c.say(&c.field(t, |t| &t.name), "");
            if !name.is_empty() && !seen.iter().any(|s| s.0 == name) {
                seen.push((name, c.field(t, |t| &t.icon), c.field(t, |t| &t.level)));
            }
        }
        let unnamed = seen.is_empty();
        if unnamed {
            seen.push((text::words(id), String::new(), String::new()));
        }

        let (mut easy, mut hard, mut difficulty) = (100, 100, vec![]);
        for d in list(g("DifficultyStatuses"), ';') {
            let Some((when, status)) = d.split_once(':') else { continue };
            let status = status.trim();
            let hp: i32 = text::split(stats.get("StatusData", status, "Boosts"), ';')
                .into_iter()
                .filter_map(|b| match text::call(b) {
                    Some(("IncreaseMaxHP", a)) => a[0].strip_suffix('%')?.trim().parse::<i32>().ok(),
                    _ => None,
                })
                .sum();
            match when.trim() {
                "STATUS_EASY" => {
                    easy += hp;
                    difficulty.push(("Explorer", status.to_string()));
                }
                "STATUS_MEDIUM" => difficulty.push(("Balanced", status.to_string())),
                "STATUS_HARD" => {
                    hard += hp;
                    difficulty.push(("Tactician", status.to_string()));
                }
                _ => {}
            }
        }
        let resistances = ["Acid", "Bludgeoning", "Cold", "Fire", "Force", "Lightning", "Necrotic", "Piercing", "Poison", "Psychic", "Radiant", "Slashing", "Thunder"]
            .into_iter()
            .filter_map(|t| {
                let v = g(&format!("{t}Resistance"));
                (!v.is_empty() && v != "None").then(|| (t.to_string(), v.split(';').map(text::words).collect::<Vec<_>>().join(", ")))
            })
            .collect::<Vec<_>>();
        // by the status's shown name, and by its code when it has none
        let mut immunities: Vec<String> = vec![];
        for s in list(g("PersonalStatusImmunities"), ';') {
            let name = match c.say(stats.get("StatusData", &s, "DisplayName"), "") {
                n if n.is_empty() || n.contains("%%%") => text::words(&s).to_lowercase(),
                n => n,
            };
            if !immunities.iter().any(|x| x.eq_ignore_ascii_case(&name)) {
                immunities.push(name);
            }
        }
        for (name, icon, level) in seen {
            out.push(Creature {
                id: id.to_string(),
                name,
                unnamed,
                icon,
                hp: num(g("Vitality")) as i32,
                hp_easy: easy,
                hp_hard: hard,
                level,
                armor: g("Armor").to_string(),
                armor_type: if g("ArmorType") == "None" { String::new() } else { text::words(g("ArmorType")) },
                abilities: std::array::from_fn(|i| num(g(ABILITIES[i + 1])) as i32),
                resources: g("ActionResources").to_string(),
                resistances: resistances.clone(),
                boosts: text::split(g("DefaultBoosts"), ';').into_iter().filter_map(|b| text::boost(b, &c.maps)).collect(),
                immunities: immunities.clone(),
                passives: list(g("Passives"), ';'),
                difficulty: difficulty.clone(),
            });
        }
    }
    out
}

fn progressions(src: &mut Source, c: &mut Common) -> (Vec<Class>, Vec<Feat>) {
    let mut lists: HashMap<String, Vec<String>> = HashMap::new();
    for (id, key) in [("SpellList", "Spells"), ("PassiveList", "Passives")] {
        for n in src.table("Lists/", id, "UUID") {
            lists.insert(n.get("UUID").to_string(), n.get(key).split([';', ',']).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect());
        }
    }
    let picks = |selectors: &str| -> Vec<(String, Vec<String>)> {
        text::split(selectors, ';')
            .into_iter()
            .filter_map(|s| {
                let (name, a) = text::call(s)?;
                let from = lists.get(a[0]).cloned().unwrap_or_default();
                let n = a.get(1).copied().unwrap_or("");
                let some = |what: &str| if n == "0" { format!("May swap {what}") } else { format!("Choose {n} {what}") };
                Some(match name {
                    "AddSpells" => ("Learns".into(), from),
                    "SelectSpells" => (some("spells"), from),
                    "SelectPassives" => (some("features"), from),
                    "ReplacePassives" => ("May swap features".into(), from),
                    "SelectSkills" => (some("skills"), vec![]),
                    "SelectSkillsExpertise" => (some("skills to be an expert in"), vec![]),
                    "SelectAbilities" => (format!("+{n} ability points"), vec![]),
                    "SelectAbilityBonus" => ("Ability bonuses +2 and +1".into(), vec![]),
                    _ => (text::words(name), from),
                })
            })
            .collect()
    };

    // progression rows by table. Subclass choices are child nodes of a row.
    let mut rows: HashMap<String, (String, Level)> = HashMap::new();
    let mut teaches: HashMap<String, Vec<(u32, Vec<String>)>> = HashMap::new();
    for nodes in src.nodes("Progressions/Progressions") {
        let choosing: HashSet<usize> = nodes.iter().filter(|n| n.id == "SubClasses").filter_map(|n| n.parent).collect();
        for (i, n) in nodes.iter().enumerate().filter(|(_, n)| n.id == "Progression") {
            if matches!(n.get("IsMulticlass"), "true" | "True" | "1") {
                continue; // what a second class gives instead of these
            }
            let level = num(n.get("Level")) as u32;
            rows.insert(
                n.get("UUID").to_string(),
                (
                    n.get("TableUUID").to_string(),
                    Level {
                        level,
                        passives: list(n.get("PassivesAdded"), ';'),
                        removed: list(n.get("PassivesRemoved"), ';'),
                        boosts: text::split(n.get("Boosts"), ';').into_iter().filter_map(|b| text::boost(b, &c.maps)).collect(),
                        picks: picks(n.get("Selectors")),
                        feat: matches!(n.get("AllowImprovement"), "true" | "True" | "1"),
                        subclass: choosing.contains(&i),
                    },
                ),
            );
        }
    }
    let mut tables: HashMap<String, Vec<Level>> = HashMap::new();
    let mut rows: Vec<_> = rows.into_iter().collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, (table, level)) in rows {
        for (_, spells) in level.picks.iter().filter(|p| p.0.contains("spells") || p.0 == "Learns") {
            teaches.entry(table.clone()).or_default().push((level.level, spells.clone()));
        }
        tables.entry(table).or_default().push(level);
    }

    let all = src.table("ClassDescriptions/", "ClassDescription", "UUID");
    let make = |n: &Node, tables: &mut HashMap<String, Vec<Level>>| {
        let mut levels = tables.remove(n.get("ProgressionTableUUID")).unwrap_or_default();
        levels.sort_by_key(|l| l.level);
        let ability = |k: &str| ABILITIES.get(num(n.get(k)) as usize).unwrap_or(&"").to_string();
        Class {
            name: c.say(n.get("DisplayName"), ""),
            text: c.say(n.get("Description"), ""),
            hp: (num(n.get("BaseHp")) as i32, num(n.get("HpPerLevel")) as i32),
            ability: ability("PrimaryAbility"),
            casting: ability("SpellCastingAbility"),
            levels,
            subclasses: vec![],
        }
    };
    let mut classes = vec![];
    let mut taught: HashMap<String, Vec<(String, u32)>> = HashMap::new();
    let mut learn = |who: &str, table: &str| {
        for (level, spells) in teaches.get(table).into_iter().flatten() {
            for s in spells {
                let v = taught.entry(s.clone()).or_default();
                match v.iter_mut().find(|x| x.0 == who) {
                    Some(x) => x.1 = x.1.min(*level),
                    None => v.push((who.to_string(), *level)),
                }
            }
        }
    };
    for n in all.iter().filter(|n| n.get("ParentGuid").is_empty()) {
        let mut class = make(n, &mut tables);
        if class.name.is_empty() || class.levels.is_empty() {
            continue;
        }
        learn(&class.name, n.get("ProgressionTableUUID"));
        for s in all.iter().filter(|s| s.get("ParentGuid") == n.get("UUID")) {
            let sub = make(s, &mut tables);
            if !sub.name.is_empty() && !sub.levels.is_empty() {
                learn(&format!("{} ({})", class.name, sub.name), s.get("ProgressionTableUUID"));
                class.subclasses.push(sub);
            }
        }
        class.subclasses.sort_by(|a, b| a.name.cmp(&b.name));
        classes.push(class);
    }
    classes.sort_by(|a: &Class, b| a.name.cmp(&b.name));
    // a spell every subclass gets belongs to the class
    for v in taught.values_mut() {
        for class in &classes {
            let of = |x: &(String, u32)| x.0.starts_with(&format!("{} (", class.name));
            let subs: Vec<u32> = v.iter().filter(|x| of(x)).map(|x| x.1).collect();
            let own = v.iter().find(|x| x.0 == class.name).map(|x| x.1);
            if subs.len() == class.subclasses.len() {
                let all = subs.iter().copied().max().unwrap_or(1);
                v.retain(|x| x.0 != class.name && !(of(x) && x.1 >= all.min(own.unwrap_or(all))));
                v.push((class.name.clone(), all.min(own.unwrap_or(all))));
            } else if let Some(own) = own {
                v.retain(|x| !(of(x) && x.1 >= own));
            }
        }
        v.sort();
    }
    c.taught = taught;

    let says: HashMap<String, Node> = src.table("Feats/FeatDescriptions", "FeatDescription", "UUID").into_iter().map(|n| (n.get("FeatId").to_string(), n)).collect();
    let mut feats: Vec<Feat> = src
        .table("Feats/Feats", "Feat", "UUID")
        .iter()
        .filter_map(|n| {
            let d = says.get(n.get("UUID"))?;
            Some(Feat {
                name: c.say(d.get("DisplayName"), ""),
                text: c.say(d.get("Description"), ""),
                passives: list(n.get("PassivesAdded"), ';'),
                picks: picks(n.get("Selectors")),
            })
        })
        .filter(|f| !f.name.is_empty())
        .collect();
    feats.sort_by(|a, b| a.name.cmp(&b.name));
    (classes, feats)
}

fn icons(src: &mut Source) -> (HashMap<String, Icon>, Vec<texture::Level>) {
    let (mut out, mut sheets) = (HashMap::new(), vec![]);
    for m in MODULES {
        for name in src.paks.list(&format!("Public/{m}/GUI/"), ".lsx") {
            let Ok(nodes) = src.paks.text(name).and_then(|s| tree::lsx(&s)) else { continue };
            let Some(path) = nodes.iter().find(|n| n.id == "TextureAtlasPath").map(|n| format!("Public/{m}/{}", n.get("Path"))) else { continue };
            if !src.paks.has(&path) {
                continue;
            }
            let sheet = match src.paks.read(&path).and_then(|b| texture::dds(&b)) {
                Ok(t) => t.levels.into_iter().next(),
                Err(e) => {
                    src.warnings.push(format!("{path}: {e}"));
                    continue;
                }
            };
            for n in nodes.iter().filter(|n| n.id == "IconUV") {
                let f = |k: &str| num(n.get(k)) as f32;
                out.insert(n.get("MapKey").to_string(), Icon { sheet: sheets.len(), uv: [f("U1"), f("V1"), f("U2"), f("V2")] });
            }
            sheets.extend(sheet);
        }
    }
    (out, sheets)
}

/// The real game's numbers. Needs an install: `BG3_PATH="D:\...\Baldur's Gate 3" cargo test`
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls() {
        assert_eq!(roll("not SavingThrow(Ability.Dexterity, SourceSpellDC())"), "Dexterity saving throw");
        assert_eq!(roll("not SavingThrow(Ability.Wisdom, 14)"), "Wisdom saving throw, DC 14");
        assert_eq!(roll("Attack(AttackType.RangedSpellAttack)"), "Ranged spell attack");
        assert_eq!(roll(""), "");
    }

    #[test]
    fn real_install() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let db = Db::load(Path::new(&path)).unwrap();
        assert!(db.warnings.is_empty(), "{:?}", db.warnings);
        let r = &db.normal;
        println!("{} items ({} spare), {} spells, {} creatures ({} unnamed), {} feats, {} icons", r.items.len(), r.items.iter().filter(|i| i.spare).count(), r.spells.len(), r.creatures.len(), r.creatures.iter().filter(|c| c.unnamed).count(), db.feats.len(), db.icons.len());
        let phalar = &r.items[r.item_at["UND_SwordInStone"]];
        assert_eq!((phalar.name.as_str(), phalar.rarity, phalar.group.as_str()), ("Phalar Aluve", Rarity::Rare, "Longswords"));
        let w = phalar.weapon.as_ref().unwrap();
        assert_eq!((w.damage.as_str(), w.versatile.as_str(), w.finesse), ("1d8", "1d10", true));
        let ball = &r.spells[r.spell_at["Projectile_Fireball"]];
        assert_eq!((ball.level, ball.damage.join(", ").as_str(), ball.roll.as_str(), ball.range.as_str()), (3, "8d6 Fire", "Dexterity saving throw", "18 m"));
        assert_eq!(ball.upcast.iter().map(|u| (u.level, u.damage.join(""))).collect::<Vec<_>>(), [(4, "9d6 Fire".into()), (5, "10d6 Fire".into()), (6, "11d6 Fire".into())]);
        assert!(ball.classes.iter().any(|c| c.0 == "Wizard" && c.1 == 5), "{:?}", ball.classes);
        let raphael = r.creatures.iter().find(|c| c.id == "GLO_Raphael").unwrap();
        assert_eq!((raphael.hp, raphael.hp_hard), (666, 130));
        let blast = &r.spells[r.spell_at["Projectile_EldritchBlast"]];
        assert!(blast.classes.contains(&("Warlock".into(), 1)) && !blast.classes.iter().any(|c| c.0.starts_with("Warlock (")), "{:?}", blast.classes);
        assert_eq!(db.classes.len(), 12);
        assert!(db.classes.iter().all(|c| c.subclasses.len() >= 4));
        assert!(!db.honour_changes("Character", "GLO_Raphael").is_empty());

        let t = std::time::Instant::now();
        let p = crate::places::load(Path::new(&path), &db.common, &db.normal).unwrap().0;
        println!("places in {:?}: {}", t.elapsed(), p.places.len());
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
        let r = &db.normal;
        let real: Vec<&Item> = r.items.iter().filter(|i| !i.spare && i.rarity > Rarity::Common && i.kind != "Object").collect();
        let lost: Vec<&str> = real.iter().filter(|i| p.of(&i.id, &i.category).is_empty()).map(|i| i.id.as_str()).collect();
        println!("{} of {} magic items have no source: {:?}", lost.len(), real.len(), lost);
        for id in std::env::var("BG3_WHERE").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
            for i in r.items.iter().filter(|i| i.name.contains(id) || i.id == id) {
                println!("== {} [{}]", i.name, i.id);
                for f in p.of(&i.id, &i.category).iter().take(8) {
                    println!("   {:?} {:?} lvl {}", p.places[f.place as usize], f.chance, f.from_level);
                }
            }
        }
        let mut areas: HashMap<(&str, &str), usize> = HashMap::new();
        p.places.iter().for_each(|x| *areas.entry((x.act, x.area.as_str())).or_default() += 1);
        let mut areas: Vec<_> = areas.into_iter().collect();
        areas.sort_by_key(|a| std::cmp::Reverse(a.1));
        println!("{:?}", &areas[..60.min(areas.len())]);
        let mut db = db;
        db.add_places(p);
        println!("{} creatures still unnamed", db.normal.creatures.iter().filter(|c| c.unnamed).count());
    }

    #[test]
    fn dump() {
        let (Ok(path), Ok(what)) = (std::env::var("BG3_PATH"), std::env::var("BG3_DUMP")) else { return };
        let db = Db::load(Path::new(&path)).unwrap();
        for i in db.normal.items.iter().filter(|i| i.name.contains(&what)) {
            println!("{} [{}] {:?} {} ac:{} spare:{} icon:{}\n  {}\n  {:?} {:?} {:?}", i.name, i.id, i.rarity, i.group, i.ac, i.spare, db.icons.contains_key(&i.icon), i.text, i.boosts, i.passives, i.spells);
        }
        for s in db.normal.spells.iter().filter(|s| s.name.contains(&what)) {
            println!("{} [{}] L{} {} | {} | {} {} | {:?} | {} | {:?} | {}", s.name, s.id, s.level, s.school, s.cost, s.range, s.area, s.damage, s.roll, s.classes, s.text);
        }
        for c in db.normal.creatures.iter().filter(|c| c.name.contains(&what)) {
            println!("{} [{}] hp {} ac {} {:?} {:?}", c.name, c.id, c.hp, c.armor, c.resistances, c.boosts);
        }
        for c in &db.classes {
            println!("{}: {:?}", c.name, c.subclasses.iter().map(|s| format!("{} ({})", s.name, s.levels.len())).collect::<Vec<_>>());
        }
        let mut groups: HashMap<&str, usize> = HashMap::new();
        db.normal.items.iter().for_each(|i| *groups.entry(&i.group).or_default() += 1);
        println!("{groups:?}");
    }
}
