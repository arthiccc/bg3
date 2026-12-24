//! Quests, conversations and what choices lead to, read from the journal, the
//! dialogue files and the story scripts.

use std::collections::{HashMap, HashSet};

use crate::advice;
use crate::db::{Common, MODULES};
use crate::pak::Paks;
use crate::places::{Drops, Tables, guids, stem};
use crate::text;
use crate::tree::{self, Node};

pub struct Step {
    pub id: String,
    pub text: String,
    /// the developers' own remark about when this happens
    pub note: String,
    /// lowest and highest over the levels it's given for
    pub xp: Option<(i32, i32)>,
    /// (item id, chance)
    pub rewards: Vec<(String, f64)>,
    pub closes: bool,
    /// comes from leaving an act or letting things move on
    pub missed: bool,
    /// script flags that set it, for steps no conversation leads to
    pub causes: Vec<String>,
}

pub struct Quest {
    pub id: String,
    pub title: String,
    pub group: String,
    /// "Act 1" and so on, "" when it runs over several
    pub act: &'static str,
    pub steps: Vec<Step>,
    pub parent: String,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Outcome {
    /// what's said next
    pub reply: String,
    pub approval: Vec<(String, i32)>,
    /// (quest, step)
    pub steps: Vec<(usize, usize)>,
}

impl Outcome {
    fn matters(&self) -> bool {
        !self.approval.is_empty() || !self.steps.is_empty()
    }
    pub fn liked(&self) -> i32 {
        self.approval.iter().map(|a| a.1).sum()
    }
}

pub struct Choice {
    /// the line this answers
    pub after: String,
    pub say: String,
    /// classes, races and so on that get this option
    pub only: Vec<String>,
    /// ("Persuasion", 15)
    pub roll: Option<(String, Option<i32>)>,
    pub good: Outcome,
    /// when the roll fails
    pub bad: Outcome,
}

pub struct Talk {
    pub id: String,
    pub title: String,
    /// tells conversations with the same people apart
    pub about: String,
    pub act: &'static str,
    pub choices: Vec<Choice>,
}

/// Something optional the game quietly gives XP for.
pub struct Extra {
    pub text: String,
    pub region: String,
    pub act: &'static str,
    pub xp: Option<(i32, i32)>,
    pub rewards: Vec<(String, f64)>,
    pub at: (usize, usize),
}

#[derive(Default)]
pub struct Quests {
    pub quests: Vec<Quest>,
    pub talks: Vec<Talk>,
    pub extras: Vec<Extra>,
    /// (quest, step) -> (talk, choice, whether it takes the roll to succeed)
    pub paths: HashMap<(usize, usize), Vec<(usize, usize, bool)>>,
    /// treasure table -> the quest or event that gives it
    pub tables: HashMap<String, (String, String)>,
    /// script -> the one or two quests it's most about
    pub scripts: HashMap<String, Vec<usize>>,
    pub warnings: Vec<String>,
}

impl Quests {
    pub fn quest(&self, id: &str) -> Option<usize> {
        self.quests.iter().position(|q| q.id == id)
    }
    /// Areas with something easy to miss: (act, area), in story order.
    pub fn areas(&self) -> Vec<(&'static str, String)> {
        let mut v: Vec<(&'static str, String)> = vec![];
        for r in REGIONS {
            let used = self.extras.iter().any(|e| e.act == r.2 && e.region == r.1) || advice::TIMERS.iter().any(|t| t.0 == r.0);
            if used && !r.1.is_empty() && !v.iter().any(|x| x.0 == r.2 && x.1 == r.1) {
                v.push((r.2, r.1.to_string()));
            }
        }
        for e in &self.extras {
            if !v.iter().any(|x| x.0 == e.act && x.1 == e.region) {
                v.push((e.act, e.region.clone()));
            }
        }
        v.sort_by_key(|x| ACTS.iter().position(|a| *a == x.0));
        v
    }
}

/// "" is for things that run over several acts.
pub const ACTS: [&str; 8] = ["Prologue", "Act 1", "Act 2", "Between act 2 and 3", "Act 3", "Finale", "Epilogue", ""];

const REGIONS: [(&str, &str, &str); 32] = [
    ("TUT", "Nautiloid", "Prologue"),
    ("CRA", "Ravaged Beach", "Act 1"),
    ("CHA", "Overgrown Ruins", "Act 1"),
    ("DEN", "Emerald Grove", "Act 1"),
    ("FOR", "Blighted Village and forest", "Act 1"),
    ("GOB", "Goblin Camp", "Act 1"),
    ("PLA", "The Risen Road", "Act 1"),
    ("HAG", "Sunlit Wetlands", "Act 1"),
    ("UND", "Underdark and Grymforge", "Act 1"),
    ("CRE", "Rosymorn Monastery and crèche", "Act 1"),
    ("CAMP", "Your camp", "Act 1"),
    ("SCL", "Shadow-Cursed Lands", "Act 2"),
    ("HAV", "Last Light Inn", "Act 2"),
    ("TWN", "Reithwin Town", "Act 2"),
    ("SHA", "Gauntlet of Shar", "Act 2"),
    ("MOO", "Moonrise Towers", "Act 2"),
    ("COL", "Mind Flayer Colony", "Act 2"),
    ("INT", "Wyrm's Lookout", "Between act 2 and 3"),
    ("WYR", "Rivington and Wyrm's Crossing", "Act 3"),
    ("BGO", "Rivington and Wyrm's Crossing", "Act 3"),
    ("LOW", "Lower City", "Act 3"),
    ("CTY", "Lower City", "Act 3"),
    ("IRN", "Iron Throne", "Act 3"),
    ("END", "High Hall", "Finale"),
    ("EPI", "Reunion Camp", "Epilogue"),
    ("ORI", "Companions", ""),
    ("GLO", "Several places", ""),
    ("NIGHT", "Your camp", ""),
    ("BHVR", "", ""),
    ("CIN", "", ""),
    ("GB", "", ""),
    ("PB", "Party banter", ""),
];

pub fn region(id: &str) -> (&'static str, &'static str) {
    let first = id.split('_').next().unwrap_or("");
    REGIONS.iter().find(|r| r.0 == first).map_or(("", ""), |r| (r.1, r.2))
}

/// Shared by every conversation.
struct Known<'a> {
    c: &'a Common,
    /// guid -> shown name
    names: &'a HashMap<String, String>,
    companions: HashSet<String>,
    tags: HashMap<String, String>,
    /// approval reaction -> who and how much
    reactions: HashMap<String, Vec<(String, i32)>>,
    classes: HashMap<String, i32>,
    /// flag -> quest steps
    flags: HashMap<String, Vec<(usize, usize)>>,
}

pub fn load(paks: &Paks, c: &Common, known_items: &HashSet<String>, tables: &Tables, names: &HashMap<String, String>) -> Quests {
    let mut out = Quests::default();
    let mut warnings = vec![];
    let mut nodes = |name: &str| -> Vec<Node> {
        let read = if name.ends_with(".lsx") { paks.text(name).and_then(|s| tree::lsx(&s)) } else { paks.read(name).and_then(|b| tree::lsf(&b)) };
        read.unwrap_or_else(|e| {
            warnings.push(format!("{name}: {e}"));
            vec![]
        })
    };
    let files = |folder: &str, top: &str| -> Vec<String> { MODULES.iter().flat_map(|m| paks.list(&format!("{top}/{m}/{folder}"), "")).filter(|n| n.ends_with(".lsx") || n.ends_with(".lsf")).map(String::from).collect() };

    // XP rewards by guid
    let mut xp: HashMap<String, (i32, i32)> = HashMap::new();
    for f in files("Levelmaps/ExperienceRewards", "Public") {
        for n in nodes(&f) {
            let v: Vec<i32> = (1..=12).filter_map(|l| n.get(&format!("Level{l}")).parse().ok()).collect();
            if let (Some(a), Some(b)) = (v.iter().min(), v.iter().max()) {
                xp.insert(n.get("UUID").to_string(), (*a, *b));
            }
        }
    }

    // the journal
    let mut groups: HashMap<String, String> = HashMap::new();
    let mut step_flags: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    let mut at: HashMap<(String, String), (usize, usize)> = HashMap::new();
    let mut memo = HashMap::new();
    let say = |h: &str| Some(c.say(h, "")).filter(|t| !t.contains("%%%")).unwrap_or_default();
    for f in files("Story/Journal/questcategory", "Mods") {
        groups.extend(nodes(&f).iter().filter(|n| n.id == "QuestCategory").map(|n| (n.get("CategoryID").to_string(), say(n.get("Description")))));
    }
    for f in files("Story/Journal/quest_prototypes", "Mods") {
        let all = nodes(&f);
        let mut mine: HashMap<usize, (usize, usize)> = HashMap::new(); // node -> step
        let mut quest: HashMap<usize, usize> = HashMap::new();
        for (i, n) in all.iter().enumerate() {
            match n.id.as_str() {
                "Quest" => {
                    let id = n.get("QuestID").to_string();
                    let group = groups.get(n.get("CategoryID")).cloned().unwrap_or_default();
                    let act = match n.get("CategoryID") {
                        "Crashside" | "Grove" | "Underdark" | "Creche" | "Act1_HiddenBoosters" => "Act 1",
                        "Shadowcurse" | "Act2_HiddenBoosters" => "Act 2",
                        "BaldursGate" | "Act3_HiddenBoosters" => "Act 3",
                        "Tutorial" => "Prologue",
                        _ => region(&id).1,
                    };
                    quest.insert(i, out.quests.len());
                    out.quests.push(Quest { title: say(n.get("QuestTitle")), parent: n.get("ParentQuestID").to_string(), id, group, act, steps: vec![] });
                }
                "QuestStep" => {
                    let Some(q) = n.parent.and_then(|p| quest.get(&p)).copied() else { continue };
                    let id = n.get("ID").to_string();
                    // 1 opens the quest, 2 closes it, 3 does both
                    let mode: u32 = n.get("UnlockDisable").parse().unwrap_or(0);
                    let missed = ["LeftAct", "LeftRegion", "LeftArea", "NoReturn", "GroveChanged", "LeftCity", "Unreachable", "StateChanged", "NoLongerAccessible"].iter().any(|k| id.contains(k)) || n.get("DevComment").starts_with("Left Act") || (mode & 2 != 0 && id.starts_with("Left"));
                    // leaving somebody well off isn't missing out, and those pay XP
                    let paid = xp.get(n.get("ExperienceReward")).is_some_and(|x| x.1 > 0);
                    let key = (q, out.quests[q].steps.len());
                    mine.insert(i, key);
                    at.insert((out.quests[q].id.clone(), id.clone()), key);
                    step_flags.entry(n.get("DialogFlagGUID").to_string()).or_default().push(key);
                    out.quests[q].steps.push(Step {
                        text: say(n.get("Description")),
                        note: n.get("DevComment").trim().to_string(),
                        xp: xp.get(n.get("ExperienceReward")).copied().filter(|x| x.1 > 0),
                        rewards: vec![],
                        closes: mode & 2 != 0,
                        missed: missed && !paid,
                        causes: vec![],
                        id,
                    });
                }
                "QuestRewardTables" | "QuestRewardOptionalTables" => {
                    let table = [n.get("QuestRewardTables"), n.get("QuestRewardOptionalTables"), n.get("Object")].into_iter().find(|t| !t.is_empty()).unwrap_or("");
                    let Some(&(q, s)) = n.parent.and_then(|p| mine.get(&p)) else { continue };
                    out.quests[q].steps[s].rewards.extend(items(&tables.drops(table, &mut memo, 0), known_items));
                    let quest = &out.quests[q];
                    let name = if quest.title.is_empty() { event(&quest.steps[s]).0 } else { quest.title.clone() };
                    let id = if quest.title.is_empty() { String::new() } else { quest.id.clone() };
                    out.tables.insert(table.to_string(), (name, id));
                }
                _ => {}
            }
        }
    }
    step_flags.remove("00000000-0000-0000-0000-000000000000");
    step_flags.remove("");

    // scripts: flags that move the journal along
    let mut sources: Vec<(&str, String)> = vec![];
    let mut chained: Vec<((usize, usize), (usize, usize))> = vec![];
    for f in MODULES.iter().flat_map(|m| paks.list(&format!("Mods/{m}/Story/RawFiles/Goals/"), ".txt")) {
        let Ok(src) = paks.text(f) else { continue };
        sources.push((f, src));
        let src = &sources[sources.len() - 1].1;
        // IF FlagSet((FLAG)x, ...) ... THEN QuestUpdate(_, "Quest", "Step")
        let mut rule: Vec<(String, String, bool)> = vec![];
        let mut acting = false;
        for line in src.lines().map(str::trim) {
            if matches!(line, "IF" | "PROC" | "QRY") {
                rule.clear();
                acting = false;
            } else if line == "THEN" {
                acting = true;
            } else if !acting && (line.starts_with("FlagSet(") || line.starts_with("DB_GlobalFlag(") || (line.starts_with("GetFlag(") && line.contains(", 1)"))) {
                rule.extend(guids(line).next().map(|g| (g.to_string(), flag_name(line, g), line.starts_with("FlagSet("))));
            } else if let (true, false, Some((_, args))) = (acting, rule.is_empty(), line.split_once("QuestUpdate(")) {
                let q: Vec<&str> = args.split('"').skip(1).step_by(2).collect();
                if let Some(k) = q.first().zip(q.get(1)).and_then(|(a, b)| at.get(&(a.to_string(), b.to_string()))).copied().filter(|_| !line.starts_with("//")) {
                    // the flag being set is what triggers it. Other flags only count when there's just one
                    for (g, name, now) in &rule {
                        if *now || rule.len() == 1 {
                            step_flags.entry(g.clone()).or_default().push(k);
                        }
                        let causes = &mut out.quests[k.0].steps[k.1].causes;
                        if !causes.contains(name) {
                            causes.push(name.clone());
                        }
                    }
                }
            }
            if !line.starts_with("DB_QuestDef_") {
                continue;
            }
            let q: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
            let key = |a: usize, b: usize| at.get(&(q.get(a)?.to_string(), q.get(b)?.to_string())).copied();
            if line.starts_with("DB_QuestDef_State(") || line.starts_with("DB_QuestDef_State_ConditionalFlag(") {
                if let (Some(k), Some(g)) = (key(0, 1), guids(line).next()) {
                    step_flags.entry(g.to_string()).or_default().push(k);
                    out.quests[k.0].steps[k.1].causes.push(flag_name(line, g));
                }
            } else if line.starts_with("DB_QuestDef_Level") {
                if let Some(k) = key(0, 1).filter(|k| out.quests[k.0].steps[k.1].closes) {
                    out.quests[k.0].steps[k.1].missed = true;
                }
            } else if line.starts_with("DB_QuestDef_ChainedState(") {
                let to = if q.len() > 3 { key(2, 3) } else { key(0, 2) };
                chained.extend(key(0, 1).zip(to));
            }
        }
    }
    // which quests each script is about, by the flags and journal steps it touches
    let mut about: HashMap<&str, Vec<usize>> = HashMap::new();
    for (g, v) in &step_flags {
        let mut q: Vec<usize> = v.iter().map(|k| k.0).collect();
        q.sort();
        q.dedup();
        about.insert(g, q);
    }
    let by_id: HashMap<String, usize> = out.quests.iter().enumerate().map(|(i, q)| (q.id.clone(), i)).collect();
    for (file, src) in sources.iter().filter(|s| !s.0.contains("Savegame") && !s.0.contains("Debug")) {
        let mut n: HashMap<usize, f64> = HashMap::new();
        for line in src.lines().map(str::trim).filter(|l| !l.starts_with("//") && !l.starts_with("DB_QuestDef_")) {
            for q in line.split('"').skip(1).step_by(2).filter_map(|x| by_id.get(x)) {
                *n.entry(*q).or_default() += 1.0;
            }
            for v in guids(line).filter_map(|g| about.get(g)) {
                for q in v {
                    *n.entry(*q).or_default() += 1.0 / v.len() as f64;
                }
            }
        }
        let mut v: Vec<(usize, f64)> = n.into_iter().filter(|(q, _)| !out.quests[*q].title.is_empty() && !out.quests[*q].id.starts_with("HIDDEN")).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let Some(top) = v.first().map(|x| x.1).filter(|t| *t >= 5.0) else { continue };
        out.scripts.insert(stem(file).to_string(), v.into_iter().filter(|x| x.1 >= top * 0.4).take(2).map(|x| x.0).collect());
    }
    // what a flag sets off also sets off the steps chained to it
    for v in step_flags.values_mut() {
        let mut i = 0;
        while i < v.len() && v.len() < 12 {
            let more: Vec<_> = chained.iter().filter(|x| x.0 == v[i]).map(|x| x.1).filter(|k| !v.contains(k)).collect();
            v.extend(more);
            i += 1;
        }
        v.sort();
        v.dedup();
    }

    // who approves
    let mut who: HashMap<String, String> = HashMap::new();
    for f in files("Origins/Origins", "Public") {
        for n in nodes(&f).iter().filter(|n| n.id == "Origin") {
            let name = c.say(n.get("DisplayName"), "");
            if !name.is_empty() {
                who.insert(n.get("UUID").to_string(), name);
            }
        }
    }
    let mut reactions: HashMap<String, Vec<(String, i32)>> = HashMap::new();
    let mut names_in = files("ApprovalRatings/Reactions/", "Public");
    paks.disk_order(&mut names_in);
    for f in names_in {
        let all = nodes(&f);
        let Some(id) = all.iter().find(|n| n.id == "Reaction" && !n.get("UUID").is_empty()).map(|n| n.get("UUID").to_string()) else { continue };
        let v = all.iter().filter(|n| !n.get("id").is_empty()).filter_map(|n| Some((who.get(n.get("id"))?.clone(), n.get("value").parse().ok().filter(|v| *v != 0)?))).collect();
        reactions.insert(id, v);
    }
    let mut tags = HashMap::new();
    for f in files("Tags/", "Public") {
        for n in nodes(&f).iter().filter(|n| !n.get("Name").is_empty()) {
            tags.insert(n.get("UUID").to_string(), n.get("Name").to_string());
        }
    }
    let mut classes = HashMap::new();
    for f in files("DifficultyClasses/", "Public") {
        for n in nodes(&f) {
            if let Some(d) = n.get("Difficulties").split(';').next().and_then(|d| d.trim().parse().ok()) {
                classes.insert(n.get("UUID").to_string(), d);
            }
        }
    }

    // conversations. The ones between other people, or shouted in passing, have no choices
    let known = Known { c, names, companions: who.values().cloned().collect(), tags, reactions, classes, flags: step_flags };
    let mut talk_files: Vec<String> = files("Story/DialogsBinary/", "Mods")
        .into_iter()
        .filter(|f| {
            let name = f.rsplit('/').next().unwrap_or("").trim_end_matches(".lsf");
            !name.split('_').any(|p| matches!(p, "AD" | "PAD" | "VB" | "CFM" | "OM" | "TUT")) && !f.contains("/Test/") && !f.contains("/SpellVocal")
        })
        .collect();
    paks.disk_order(&mut talk_files);
    let mut seen: HashMap<String, usize> = HashMap::new();
    for f in talk_files {
        let all = nodes(&f);
        let Some(t) = talk(&f, &all, &known) else { continue };
        // a later module's version of a conversation replaces the earlier one
        match seen.get(&t.id) {
            Some(i) if !out.talks[*i].choices.is_empty() => out.talks[*i] = t,
            _ => {
                seen.insert(t.id.clone(), out.talks.len());
                out.talks.push(t);
            }
        }
    }
    out.talks.sort_by(|a, b| a.title.cmp(&b.title).then(a.about.cmp(&b.about)).then(a.id.cmp(&b.id)));
    for (t, talk) in out.talks.iter().enumerate() {
        for (n, ch) in talk.choices.iter().enumerate() {
            for (o, ok) in [(&ch.good, true), (&ch.bad, false)] {
                for s in &o.steps {
                    out.paths.entry(*s).or_default().push((t, n, ok));
                }
            }
        }
    }

    // the events the journal never shows
    for (q, quest) in out.quests.iter().enumerate().filter(|(_, q)| q.id.starts_with("HIDDEN")) {
        for (s, step) in quest.steps.iter().enumerate().filter(|(_, s)| s.xp.is_some() || !s.rewards.is_empty()) {
            if step.id.starts_with("TEST") {
                continue;
            }
            let (text, mut place) = event(step);
            // some only say where they are in the quest's own name: HIDDEN_HAG_Reward
            let mut act = region(&step.id).1;
            if place.is_empty() {
                let whole = region(quest.id.trim_start_matches("HIDDEN_"));
                (place, act) = (whole.0.to_string(), whole.1);
            }
            if act.is_empty() {
                act = quest.act;
            }
            out.extras.push(Extra { text, region: place, act, xp: step.xp, rewards: step.rewards.clone(), at: (q, s) });
        }
    }
    out.extras.sort_by(|a, b| a.act.cmp(b.act).then(a.region.cmp(&b.region)).then(a.text.cmp(&b.text)));
    out.warnings = warnings;
    out
}

/// "Win Chicken Chase once in GOB" -> ("Win Chicken Chase once", "Goblin Camp")
fn event(s: &Step) -> (String, String) {
    let place = region(&s.id).0.to_string();
    let mut t = if !s.note.is_empty() && !s.note.starts_with("Designer") && !s.note.contains("eward") { s.note.clone() } else if !s.text.is_empty() { s.text.clone() } else { s.id.split_once('_').map_or(s.id.clone(), |x| text::words(x.1)) };
    for (code, _, _) in REGIONS {
        for cut in [format!(" at the {code}"), format!(" in {code}"), format!(" at {code}")] {
            t = t.replace(&cut, "");
        }
        if let Some(rest) = t.strip_prefix(&format!("{code} - ")) {
            t = rest.to_string();
        }
    }
    if let Some(x) = t.strip_prefix("Successful check for ") {
        t = format!("Spot or pass the check: {}", x.replace(" Booster", ""));
    }
    let t = t.trim().trim_end_matches('.').to_string();
    let mut c = t.chars();
    (c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()), place)
}

fn items(d: &Drops, known: &HashSet<String>) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = d.items().filter(|(id, _)| known.contains(*id)).map(|(id, p)| (id.to_string(), p)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// "(FLAG)DEN_Hideout_Event_Thanked_1234..." -> "Hideout Thanked"
fn flag_name(line: &str, guid: &str) -> String {
    let before = line.split(guid).next().unwrap_or("").trim_end_matches('_');
    let name = before.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
    let parts: Vec<&str> = name.split('_').filter(|p| !matches!(*p, "State" | "Event" | "HasMet" | "Quest" | "GLO" | "WLD") && region(p).1.is_empty()).collect();
    text::words(&parts.join("_"))
}

/// Tags worth showing: classes, races, backgrounds, origins.
fn tag_name(t: &str) -> Option<String> {
    let skip = ["AVATAR", "PLAYABLE", "HUMANOID", "FEMALE", "MALE", "GENDER", "BODYTYPE", "REALLY", "AI_", "HAG_", "ORI_", "CAN_", "NON", "HENCHMAN", "SHORT"];
    let keep = t.chars().all(|c| c.is_uppercase() || c == '_') && !skip.iter().any(|s| t.starts_with(s)) && t.len() > 2;
    keep.then(|| {
        let t = t.trim_start_matches("BACKGROUND_").trim_start_matches("CLASS_").to_lowercase().replace('_', " ");
        let mut c = t.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
    })
}

/// One node of a conversation.
#[derive(Default)]
struct Line {
    kind: String,
    text: String,
    children: Vec<String>,
    jump: String,
    /// for an Alias, the node it repeats
    source: String,
    root: bool,
    skill: String,
    dc: String,
    success: bool,
    approval: String,
    sets: Vec<String>,
    tags: Vec<String>,
}

fn talk(file: &str, nodes: &[Node], k: &Known) -> Option<Talk> {
    let mut lines: HashMap<String, Line> = HashMap::new();
    let mut order: Vec<String> = vec![];
    let mut owner: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut speakers: Vec<String> = vec![];
    for (i, n) in nodes.iter().enumerate() {
        if n.id == "node" {
            owner[i] = Some(order.len());
            let g = |k: &str| n.get(k).to_string();
            let yes = |k: &str| matches!(n.get(k), "1" | "True" | "true");
            order.push(g("UUID"));
            lines.insert(
                g("UUID"),
                Line {
                    kind: g("constructor"),
                    jump: g("jumptarget"),
                    source: g("SourceNode"),
                    root: yes("Root"),
                    skill: [n.get("Skill"), n.get("Ability")].into_iter().find(|s| !s.is_empty() && *s != "None").map(text::words).unwrap_or_default(),
                    dc: g("DifficultyClassID"),
                    success: yes("Success"),
                    approval: g("ApprovalRatingID"),
                    ..Default::default()
                },
            );
            continue;
        }
        owner[i] = n.parent.and_then(|p| owner.get(p).copied().flatten());
        if n.id == "speaker" {
            if let Some(name) = n.get("list").split(';').find_map(|g| k.names.get(g.trim())).filter(|s| !s.is_empty() && !speakers.contains(s)) {
                speakers.push(name.clone());
            }
            continue;
        }
        let Some(l) = owner[i].and_then(|o| lines.get_mut(&order[o])) else { continue };
        let above = |d: usize| {
            let mut p = n.parent;
            for _ in 1..d {
                p = p.and_then(|p| nodes[p].parent);
            }
            p.map(|p| &nodes[p])
        };
        match n.id.as_str() {
            "child" => l.children.push(n.get("UUID").to_string()),
            "TagText" if l.text.is_empty() => l.text = named(&k.c.say(n.get("TagText"), "")),
            "flag" => {
                let (Some(group), Some(set)) = (above(1), above(2)) else { continue };
                let on = matches!(n.get("value"), "1" | "True" | "true");
                match (set.id.as_str(), group.get("type")) {
                    ("setflags", "Global" | "Object" | "Quest") if on => l.sets.push(n.get("UUID").to_string()),
                    ("checkflags", "Tag") if on => l.tags.push(n.get("UUID").to_string()),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    let id = file.rsplit('/').next()?.trim_end_matches(".lsf").to_string();
    let asks = |l: &Line| l.kind == "TagQuestion";
    // the NPC line before each choice
    let mut after: HashMap<&str, &str> = HashMap::new();
    for u in &order {
        let l = &lines[u];
        if matches!(l.kind.as_str(), "TagAnswer" | "TagGreeting" | "TagCinematic") && !l.text.is_empty() {
            for c in &l.children {
                after.entry(c).or_insert(&l.text);
            }
        }
    }
    let mut choices = vec![];
    for u in &order {
        let l = &lines[u];
        if !asks(l) && l.kind != "ActiveRoll" {
            continue;
        }
        let mut good = Outcome::default();
        let mut bad = Outcome::default();
        let rolls = l.kind == "ActiveRoll";
        if rolls {
            take(l, k, &mut good);
            take(l, k, &mut bad);
            for c in &l.children {
                let Some(r) = end_of(&lines, c) else { continue };
                let to = if r.success { &mut good } else { &mut bad };
                walk(&lines, r, k, to);
            }
        } else {
            walk(&lines, l, k, &mut good);
        }
        if !good.matters() && !bad.matters() {
            continue;
        }
        if l.text.is_empty() {
            continue;
        }
        choices.push(Choice {
            after: after.get(u.as_str()).unwrap_or(&"").to_string(),
            say: l.text.clone(),
            only: l.tags.iter().filter_map(|t| tag_name(k.tags.get(t)?)).collect(),
            roll: rolls.then(|| (if l.skill.is_empty() { "Roll".to_string() } else { l.skill.clone() }, k.classes.get(&l.dc).copied())),
            good,
            bad,
        });
    }
    if choices.is_empty() {
        return None;
    }
    // companions are listed whenever they could chip in
    let main: Vec<String> = speakers.iter().filter(|s| !k.companions.contains(*s)).take(3).cloned().collect();
    let about = text::words(id.split_once('_').filter(|x| !region(x.0).1.is_empty() || x.0 == "GLO" || x.0 == "CAMP").map_or(id.as_str(), |x| x.1).trim_end_matches("_PostEA"));
    let title = if !main.is_empty() { main.join(", ") } else { speakers.first().cloned().unwrap_or_else(|| about.clone()) };
    let act = match region(&id).1 {
        "" => ["Act1", "Act2", "Act3"].iter().find(|a| file.contains(&format!("/{a}"))).map_or("", |a| match *a {
            "Act1" => "Act 1",
            "Act2" => "Act 2",
            _ => "Act 3",
        }),
        a => a,
    };
    Some(Talk { id, title, about, act, choices })
}

/// "I'm [GEN_PlayerName_c11e...]." -> "I'm (your name)."
fn named(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((code, tail)) = after.split_once(']') else { break };
        out += before;
        out += if code.contains("PlayerName") { "(your name)" } else if guids(code).next().is_some() { "(...)" } else { "" };
        if !code.contains("PlayerName") && guids(code).next().is_none() {
            out += &format!("[{code}]");
        }
        rest = tail;
    }
    out + rest
}

fn take(l: &Line, k: &Known, out: &mut Outcome) {
    for (who, n) in k.reactions.get(&l.approval).into_iter().flatten() {
        match out.approval.iter_mut().find(|a| a.0 == *who) {
            // different versions of the same reply: the stronger reaction
            Some(a) if n.abs() > a.1.abs() => a.1 = *n,
            Some(_) => {}
            None => out.approval.push((who.clone(), *n)),
        }
    }
    for s in l.sets.iter().filter_map(|f| k.flags.get(f)).flatten() {
        if !out.steps.contains(s) {
            out.steps.push(*s);
        }
    }
}

/// Follows jumps to the node that counts.
fn end_of<'a>(lines: &'a HashMap<String, Line>, id: &str) -> Option<&'a Line> {
    let mut l = lines.get(id)?;
    for _ in 0..8 {
        if l.kind != "Jump" {
            break;
        }
        l = lines.get(&l.jump)?;
    }
    Some(l)
}

/// Everything that follows from a line until the player gets to choose again.
fn walk(lines: &HashMap<String, Line>, from: &Line, k: &Known, out: &mut Outcome) {
    take(from, k, out);
    let mut todo: Vec<&str> = from.children.iter().rev().map(String::as_str).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    while let Some(id) = todo.pop() {
        if !seen.insert(id) || seen.len() > 200 {
            continue;
        }
        let Some(l) = lines.get(id) else { continue };
        // an Alias shows another node's line with its own consequences
        let shown = if l.kind == "Alias" { lines.get(&l.source).unwrap_or(l) } else { l };
        if matches!(shown.kind.as_str(), "TagQuestion" | "ActiveRoll" | "PassiveRoll") {
            continue;
        }
        if l.kind == "Jump" {
            // jumping back to a greeting or menu isn't a consequence
            if let Some(t) = lines.get(&l.jump).filter(|t| !t.root) {
                if !matches!(t.kind.as_str(), "TagQuestion" | "ActiveRoll") {
                    todo.push(&l.jump);
                }
            }
            continue;
        }
        if out.reply.is_empty() && !shown.text.is_empty() {
            out.reply = shown.text.clone();
        }
        take(l, k, out);
        todo.extend(l.children.iter().rev().map(String::as_str));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let g = "8910f084-c9ad-2336-c6a7-098d71914529";
        assert_eq!(flag_name(&format!("DB_QuestDef_State((FLAG)FOR_GnomeGoblinsDead_{g}, \"A\", \"B\");"), g), "Gnome Goblins Dead");
        assert_eq!(region("GOB_ChickenChase_Won"), ("Goblin Camp", "Act 1"));
        assert_eq!(tag_name("BARD"), Some("Bard".into()));
        assert_eq!(tag_name("REALLY_GALE"), None);
    }

    #[test]
    fn real_quests() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let db = crate::db::Db::load(path).unwrap();
        let (mut found, rest) = crate::places::load(path, &db.common, &db.normal).unwrap();
        let t = std::time::Instant::now();
        let ids = db.normal.items.iter().map(|i| i.id.clone()).collect();
        let q = load(&rest.paks, &db.common, &ids, &rest.tables, &rest.names);
        println!("{:?}: {} quests, {} talks, {} choices, {} extras, {} steps with a path", t.elapsed(), q.quests.len(), q.talks.len(), q.talks.iter().map(|t| t.choices.len()).sum::<usize>(), q.extras.len(), q.paths.len());
        println!("warnings {} {:?}", q.warnings.len(), &q.warnings[..q.warnings.len().min(5)]);
        let mut who: HashMap<&str, usize> = HashMap::new();
        q.talks.iter().flat_map(|t| &t.choices).flat_map(|c| c.good.approval.iter()).for_each(|a| *who.entry(&a.0).or_default() += 1);
        println!("{who:?}");
        for a in advice::ADVICE {
            let i = q.quest(a.quest).unwrap_or_else(|| panic!("no quest {}", a.quest));
            for b in a.best {
                assert!(q.quests[i].steps.iter().any(|s| s.id == *b), "{} has no {b}", a.quest);
            }
        }
        for t in advice::TIMERS {
            assert!(!region(t.0).0.is_empty() && (t.1.is_empty() || q.quest(t.1).is_some()), "{t:?}");
        }
        let title = |s: &str| q.scripts.get(s).map(|v| v.iter().map(|i| q.quests[*i].title.as_str()).collect::<Vec<_>>());
        assert_eq!(title("Act3_GEN_OrinsAbduction"), Some(vec!["Get Orin's Netherstone"]));
        found.name_quests(&q.tables);
        // Orin's dagger waits off the map until a script hands it over
        let show = |id: &str| found.sure(id).map(|p| (p.how, p.who.clone(), p.at, title(&p.script), p.quest.clone())).collect::<Vec<_>>();
        println!("{:?}\n{:?}", show("MAG_WYR_Orin_Bhaalist_Dagger"), show("MAG_PHB_Ring_Of_Protection"));
        assert!(show("MAG_WYR_Orin_Bhaalist_Dagger").iter().any(|p| p.1 == "Orin the Red" || p.1 == "Orin"));
        assert!(show("MAG_WYR_Orin_Bhaalist_Dagger").iter().all(|p| p.2.is_none()));
        assert!(show("MAG_PHB_Ring_Of_Protection").iter().any(|p| p.4 == "DEN_IdolTheft"));
        for a in q.areas() {
            println!("area {a:?}");
        }
        for i in (0..q.quests.len()).filter(|i| q.quests[*i].act == std::env::var("BG3_ACT").unwrap_or("Act 1".into()) && !q.quests[*i].id.starts_with("HIDDEN")) {
            let id = &q.quests[i].id;
            println!("== {id} | {} [{}] {}", q.quests[i].title, q.quests[i].group, q.quests[i].act);
            for (n, s) in q.quests[i].steps.iter().enumerate().filter(|(_, s)| s.closes) {
                println!("  {} xp {:?} missed {} {:?} | {} | {:?}", s.id, s.xp, s.missed, s.rewards, s.text, s.causes);
                for (t, c, ok) in q.paths.get(&(i, n)).into_iter().flatten().take(4) {
                    let ch = &q.talks[*t].choices[*c];
                    println!("      [{}] {:?} {} {} -> {:?}", q.talks[*t].title, ch.roll, if *ok { "ok" } else { "FAIL" }, ch.say, if *ok { &ch.good.approval } else { &ch.bad.approval });
                }
            }
        }
        for want in std::env::var("BG3_TALK").unwrap_or_default().split(',').filter(|w| !w.is_empty()) {
            for t in q.talks.iter().filter(|t| t.id.contains(want)) {
                println!("## {} | {} | {}", t.id, t.title, t.act);
                for c in &t.choices {
                    let st = |o: &Outcome| o.steps.iter().map(|s| format!("{}/{}", q.quests[s.0].id, q.quests[s.0].steps[s.1].id)).collect::<Vec<_>>();
                    println!("   > {} {:?} {:?} => {:?} {:?} || {:?} {:?}", c.say, c.only, c.roll, c.good.approval, st(&c.good), c.bad.approval, st(&c.bad));
                }
            }
        }
        for e in q.extras.iter().filter(|e| e.act == "Act 1").take(70) {
            println!("  * {} | {} | {:?} {:?} paths {}", e.region, e.text, e.xp, e.rewards, q.paths.get(&e.at).map_or(0, Vec::len));
        }
    }
}
