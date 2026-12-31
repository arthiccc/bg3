//! What each answer does, written behind the answer in the game itself.
//!
//! The game reads loose text files from Data/Localization before its own, so
//! this makes a copy of the English text with "[DC 10 | pass: +1 Gale]" added to
//! the answers. Nothing of the game's is changed: deleting the file undoes it,
//! and only whoever has it sees it.
// the only file in here that writes anything. it asked nicely first

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::db::{MODULES, data_folder};
use crate::pak::Paks;
use crate::quests::Quests;
use crate::tree::{self, Node};

const TEXT: &str = "Localization/English/english.loca";

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum State {
    Off,
    On,
    /// the game's text has changed since
    Old,
    /// somebody else's file is there
    Other,
}

fn places(folder: &Path) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let data = data_folder(folder)?;
    let dir = data.join("Localization").join("English");
    Some((dir.join("english.loca"), dir.join("bg3-outcomes.txt"), data.join("Localization").join("English.pak")))
}

/// Changes whenever the game's text does.
fn stamp(pak: &Path) -> String {
    let Ok(m) = std::fs::metadata(pak) else { return String::new() };
    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs());
    format!("{} {t}", m.len())
}

pub fn state(folder: &Path) -> State {
    let Some((file, note, pak)) = places(folder) else { return State::Off };
    if !file.exists() {
        return State::Off;
    }
    match std::fs::read_to_string(note) {
        Ok(n) if n.trim() == stamp(&pak) => State::On,
        Ok(_) => State::Old,
        Err(_) => State::Other,
    }
}

/// Makes the file. How many answers got something.
pub fn write(folder: &Path, q: &Quests) -> Result<usize, String> {
    let (file, note, pak) = places(folder).ok_or("The game folder is gone")?;
    let (bytes, n) = make(&Paks::open(&data_folder(folder).ok_or("The game folder is gone")?)?, q)?;
    let go = || -> std::io::Result<()> {
        std::fs::create_dir_all(file.parent().expect("it's in a folder"))?;
        // a text mod that was there is kept next to it
        if file.exists() && !note.exists() {
            std::fs::rename(&file, file.with_extension("loca.bak"))?;
        }
        let half = file.with_extension("loca.part");
        std::fs::write(&half, bytes)?;
        std::fs::rename(&half, &file)?;
        std::fs::write(&note, stamp(&pak))
    };
    go().map_err(|e| format!("Couldn't write the file: {e}. Close the game and try again"))?;
    Ok(n)
}

pub fn remove(folder: &Path) -> Result<(), String> {
    let (file, note, _) = places(folder).ok_or("The game folder is gone")?;
    if !note.exists() {
        return Ok(()); // not ours
    }
    let gone = |p: &Path| match std::fs::remove_file(p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Couldn't delete the file: {e}. Close the game and try again")),
        _ => Ok(()),
    };
    gone(&file)?;
    gone(&note)
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Mark {
    Likes(String, i32),
    Fight,
    Guards,
    Jail,
    Joins,
    /// which oath, "" for any
    Oath(String),
    /// dating or partnered, who, and whether it starts
    Love(bool, String, bool),
    Ends(String, String),
}

type Marks = BTreeSet<Mark>;

/// What surely follows, and everything that could.
#[derive(Clone, Default, PartialEq, Debug)]
struct After {
    sure: Marks,
    any: Marks,
}

impl After {
    fn with(&self, own: &Marks) -> After {
        After { sure: &self.sure | own, any: &self.any | own }
    }
    fn both(all: impl Iterator<Item = After>) -> After {
        all.reduce(|a, b| After { sure: &a.sure & &b.sure, any: &a.any | &b.any }).unwrap_or_default()
    }
}

fn on(s: &str) -> bool {
    matches!(s, "1" | "True" | "true")
}

/// What a flag means, going by the name the developers gave it.
fn marks(name: &str, set: bool) -> Vec<Mark> {
    let mut out = vec![];
    if set {
        let not = ["Cancel", "Prevent", "Avoid", "Not", "Stop", "Could", "Reacted", "Knows", "Asked"];
        if name.contains("Hostil") && !not.iter().any(|n| name.contains(n)) || ["Event_Fight", "Event_Attack", "Event_StartCombat", "Event_StartFight"].iter().any(|e| name.ends_with(e)) {
            out.push(Mark::Fight);
        }
        match name {
            "CRIME_CallGuardsFromDialog" => out.push(Mark::Guards),
            "Allow_Arrest" => out.push(Mark::Jail),
            "OriginAddToParty" => out.push(Mark::Joins),
            _ => {}
        }
        if let Some(oath) = name.strip_prefix("GLO_PaladinOathbreaker_Event_").and_then(|n| n.strip_suffix("BrokeOath")).filter(|o| ["", "Crown", "Devotion", "Ancients", "Vengeance"].contains(o)) {
            out.push(Mark::Oath(oath.into()));
        }
    }
    for (kind, dating) in [("ORI_State_Dating", true), ("ORI_State_Partnered", false)] {
        let Some(who) = name.strip_prefix(kind).map(|w| w.strip_prefix("With").unwrap_or(w)) else { continue };
        if ["Laezel", "Astarion", "Wyll", "Karlach", "Gale", "Minthara", "Shadowheart", "Halsin"].contains(&who) {
            out.push(Mark::Love(dating, who.replace("Laezel", "Lae'zel"), set));
        }
    }
    out
}

#[derive(Default)]
struct Line<'a> {
    kind: &'a str,
    node: Option<&'a Node>,
    children: Vec<&'a str>,
    texts: Vec<&'a str>,
    own: Marks,
    /// only comes up if something else is so
    gated: bool,
}

impl Line<'_> {
    fn get(&self, k: &str) -> &str {
        self.node.map_or("", |n| n.get(k))
    }
}

struct Tree<'a> {
    lines: HashMap<&'a str, Line<'a>>,
    order: Vec<&'a str>,
    known: HashMap<&'a str, After>,
}

impl<'a> Tree<'a> {
    fn new(nodes: &'a [Node], names: &HashMap<String, String>, q: &Quests) -> Self {
        let mut lines: HashMap<&str, Line> = HashMap::new();
        let mut order = vec![];
        let mut owner: Vec<Option<&str>> = vec![None; nodes.len()];
        for (i, n) in nodes.iter().enumerate() {
            if n.id == "node" {
                let id = n.get("UUID");
                let own = q.reactions.get(n.get("ApprovalRatingID")).into_iter().flatten().map(|(w, x)| Mark::Likes(w.clone(), *x)).collect();
                lines.insert(id, Line { kind: n.get("constructor"), node: Some(n), own, ..Default::default() });
                order.push(id);
                owner[i] = Some(id);
                continue;
            }
            owner[i] = n.parent.and_then(|p| owner[p]);
            let Some(l) = owner[i].and_then(|o| lines.get_mut(o)) else { continue };
            match n.id.as_str() {
                "child" => l.children.push(n.get("UUID")),
                "TagText" => l.texts.extend(n.get("TagText").split(';').next().filter(|t| !t.is_empty())),
                "flag" => {
                    let Some(group) = n.parent.map(|p| &nodes[p]) else { continue };
                    match group.parent.map_or("", |p| nodes[p].id.as_str()) {
                        "checkflags" => l.gated = true,
                        "setflags" => {
                            let (id, set) = (n.get("UUID"), on(n.get("value")));
                            l.own.extend(marks(names.get(id).map_or("", String::as_str), set));
                            if let Some((quest, title)) = q.ends.get(id).filter(|e| set && group.get("type") == "Quest" && !e.1.contains('%')) {
                                l.own.insert(Mark::Ends(quest.clone(), title.clone()));
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        Tree { lines, order, known: HashMap::new() }
    }

    /// The line itself, or the one an Alias repeats, if it's something to answer.
    fn question(&self, id: &str) -> Option<&Line<'a>> {
        let l = self.lines.get(id)?;
        let l = if l.kind == "Alias" { self.lines.get(l.get("SourceNode"))? } else { l };
        matches!(l.kind, "TagQuestion" | "ActiveRoll").then_some(l)
    }

    /// The first child that's allowed to is the one that happens.
    fn next(&mut self, ids: &[&'a str], path: &mut Vec<&'a str>) -> After {
        let mut all = vec![];
        for &id in ids {
            let Some(l) = self.lines.get(id) else { continue };
            let (free, asks) = (!l.gated, self.question(id).is_some());
            let plain = free && !on(l.get("optional")) && !on(l.get("ShowOnce")) && l.get("GroupID").is_empty() && !matches!(l.kind, "RollResult" | "FallibleQuestionResult");
            all.push(if asks { After::default() } else { self.run(id, path) });
            if if asks { free } else { plain } {
                break;
            }
        }
        After::both(all.into_iter())
    }

    /// Everything from a line until the player answers again.
    fn run(&mut self, id: &'a str, path: &mut Vec<&'a str>) -> After {
        if let Some(a) = self.known.get(id) {
            return a.clone();
        }
        if path.contains(&id) || path.len() > 300 {
            return After::default();
        }
        let Some(l) = self.lines.get(id) else { return After::default() };
        let own = l.own.clone();
        path.push(id);
        let a = if l.kind == "Jump" {
            let to = l.node.map_or("", |n| n.get("jumptarget"));
            let after = l.get("jumptargetpoint") == "2";
            match self.lines.get(to) {
                // back to a greeting or menu isn't a consequence
                Some(t) if !on(t.get("Root")) => {
                    if after {
                        let ids = t.children.clone();
                        self.next(&ids, path)
                    } else if self.question(to).is_some() {
                        After::default()
                    } else {
                        self.run(to, path)
                    }
                }
                _ => After::default(),
            }
        } else {
            let ids = l.children.clone();
            self.next(&ids, path)
        };
        path.pop();
        let a = a.with(&own);
        self.known.insert(id, a.clone());
        a
    }
}

/// An answer: its roll's DC, what happens, and what happens if the roll fails.
type Answer = (Option<i32>, After, Option<After>);

/// Text handle -> what the answers with it do. Often the same line in several places.
fn answers(t: &mut Tree, q: &Quests, out: &mut HashMap<String, Vec<Answer>>, spoken: &mut HashSet<String>) {
    for id in t.order.clone() {
        let l = &t.lines[id];
        let Some(shown) = t.question(id) else {
            spoken.extend(l.texts.iter().map(|x| x.to_string()));
            continue;
        };
        let texts: BTreeSet<&str> = shown.texts.iter().copied().collect();
        let ids = if l.children.is_empty() { shown.children.clone() } else { l.children.clone() };
        let own = l.own.clone();
        let roll = (shown.kind == "ActiveRoll").then(|| q.classes.get(shown.get("DifficultyClassID")).copied());
        let mut path = vec![id];
        let a = match roll {
            Some(dc) => {
                let of = |ok: bool| ids.iter().copied().filter(|c| t.lines.get(c).is_some_and(|l| if ok { on(l.get("Success")) } else { !on(l.get("Success")) && l.kind == "RollResult" })).collect::<Vec<_>>();
                let (pass, fail) = (of(true), of(false));
                (dc, t.next(&pass, &mut path).with(&own), Some(t.next(&fail, &mut path).with(&own)))
            }
            None => (None, t.next(&ids, &mut path).with(&own), None),
        };
        for x in texts {
            let v = out.entry(x.to_string()).or_default();
            if !v.contains(&a) {
                v.push(a.clone());
            }
        }
    }
}

/// "+5 Astarion", "-1 Gale, Wyll"
fn likes(who: &BTreeMap<String, i32>) -> Vec<String> {
    const ALL: [&str; 6] = ["Astarion", "Gale", "Karlach", "Lae'zel", "Shadowheart", "Wyll"];
    let steps: BTreeSet<i32> = who.values().copied().collect();
    let mut out = vec![];
    for n in steps.iter().rev() {
        let names: Vec<&str> = who.iter().filter(|(w, x)| *x == n && *w != "Alfira").map(|(w, _)| w.as_str()).collect();
        if steps.len() == 1 && ALL.iter().all(|a| names.contains(a)) {
            out.push(format!("{n:+} everyone"));
        } else if !names.is_empty() {
            out.push(format!("{n:+} {}", names.join(", ")));
        }
    }
    out
}

fn approval(m: &Marks) -> BTreeMap<String, i32> {
    let mut out: BTreeMap<String, i32> = BTreeMap::new();
    for x in m {
        if let Mark::Likes(w, n) = x {
            let had = out.entry(w.clone()).or_default();
            if n.abs() > had.abs() {
                *had = *n;
            }
        }
    }
    // could go either way, so it's not worth saying
    out.retain(|w, n| !m.contains(&Mark::Likes(w.clone(), -*n)));
    out
}

fn say(sure: &Marks, any: &Marks) -> Vec<String> {
    let maybe = any - sure;
    let on = approval(sure);
    let mut out = likes(&on);
    for (m, name) in [(Mark::Fight, "fight"), (Mark::Guards, "guards called"), (Mark::Jail, "jail"), (Mark::Joins, "joins your party")] {
        if sure.contains(&m) {
            out.push(name.into());
        }
    }
    let oaths: Vec<&str> = sure.iter().filter_map(|m| if let Mark::Oath(o) = m { Some(o.as_str()) } else { None }).collect();
    if oaths.contains(&"") {
        out.push("breaks Paladin oath".into());
    } else if !oaths.is_empty() {
        out.push(format!("breaks Paladin oath ({})", oaths.join(", ")));
    }
    let love = |m: &Marks, start: bool| -> BTreeSet<String> { m.iter().filter_map(|m| if let Mark::Love(_, w, s) = m { (*s == start).then(|| w.clone()) } else { None }).collect() };
    let with = love(sure, true);
    out.extend(with.iter().map(|w| format!("romance with {w}")));
    let over: Vec<String> = love(sure, false).difference(&with).cloned().collect();
    match over.len() {
        0 => {}
        1..=3 => out.push(format!("ends romance with {}", over.join(", "))),
        _ => out.push(format!("ends romance with everyone{}", if with.is_empty() { "" } else { " else" })),
    }
    // two endings of one quest at once means the script picks by something else
    let ends: Vec<(&String, &String)> = sure.iter().filter_map(|m| if let Mark::Ends(q, t) = m { Some((q, t)) } else { None }).collect();
    let titles: BTreeSet<&String> = ends.iter().filter(|e| ends.iter().filter(|x| x.0 == e.0).count() == 1).map(|e| e.1).collect();
    out.extend(titles.iter().take(2).map(|t| format!("ends quest \"{t}\"")));
    let mut may = approval(&maybe);
    may.retain(|w, _| !on.contains_key(w));
    let mut may = likes(&may);
    if maybe.contains(&Mark::Fight) {
        may.push("fight".into());
    }
    if oaths.is_empty() && maybe.iter().any(|m| matches!(m, Mark::Oath(_))) {
        may.push("breaks Paladin oath".into());
    }
    may.extend(love(&maybe, true).difference(&with).map(|w| format!("romance with {w}")));
    if !may.is_empty() {
        out.push(format!("maybe {}", may.join("; ")));
    }
    out
}

/// What goes behind an answer. Empty if it does nothing worth telling, or
/// something else each time.
fn line(all: &[Answer]) -> String {
    let rolls = all.iter().filter(|a| a.2.is_some()).count();
    if all.len() > 6 || (rolls > 0 && rolls < all.len()) {
        return String::new();
    }
    let good = After::both(all.iter().map(|a| a.1.clone()));
    if rolls == 0 {
        return say(&good.sure, &good.any).join(" | ");
    }
    let bad = After::both(all.iter().filter_map(|a| a.2.clone()));
    let mut out = vec![];
    if let Some(dc) = all[0].0.filter(|dc| *dc > 0 && all.iter().all(|a| a.0 == Some(*dc))) {
        out.push(format!("DC {dc}"));
    }
    let always = &good.sure & &bad.sure;
    out.extend(say(&always, &always));
    for (name, a) in [("pass", &good), ("fail", &bad)] {
        let s = say(&(&a.sure - &always), &(&a.any - &always));
        if !s.is_empty() {
            out.push(format!("{name}: {}", s.join("; ")));
        }
    }
    out.join(" | ")
}

fn make(paks: &Paks, q: &Quests) -> Result<(Vec<u8>, usize), String> {
    let list = |top: &str, folder: &str| -> Vec<&str> { MODULES.iter().flat_map(|m| paks.list(&format!("{top}/{m}/{folder}"), ".lsf")).collect() };
    // a later module's version of a conversation replaces the earlier one
    let mut talks: HashMap<&str, &str> = HashMap::new();
    for f in list("Mods", "Story/DialogsBinary/").into_iter().filter(|f| !f.contains("/Test")) {
        talks.insert(f.splitn(3, '/').nth(2).unwrap_or(f), f);
    }
    let mut talks: Vec<String> = talks.into_values().map(String::from).collect();
    paks.disk_order(&mut talks);
    let talks: Vec<Vec<Node>> = talks.iter().filter_map(|f| tree::lsf(&paks.read(f).ok()?).ok()).collect();

    let used: HashSet<&str> = talks.iter().flatten().filter(|n| n.id == "flag").map(|n| n.get("UUID")).collect();
    let mut flags: Vec<String> = ["Flags/"].iter().flat_map(|f| list("Public", f)).filter(|f| f.rsplit('/').next().and_then(|n| n.split('.').next()).is_some_and(|n| used.contains(n))).map(String::from).collect();
    paks.disk_order(&mut flags);
    let mut names = HashMap::new();
    for n in flags.iter().filter_map(|f| tree::lsf(&paks.read(f).ok()?).ok()).flatten().filter(|n| !n.get("Name").is_empty()) {
        names.insert(n.get("UUID").to_string(), n.get("Name").to_string());
    }

    let (mut all, mut spoken) = (HashMap::new(), HashSet::new());
    for t in &talks {
        answers(&mut Tree::new(t, &names, q), q, &mut all, &mut spoken);
    }
    all.retain(|h, _| !spoken.contains(h));
    let mut n = 0;
    let out = tree::reword(&paks.read(TEXT)?, |handle, text| {
        let more = all.get(handle).map(|a| line(a)).filter(|m| !m.is_empty() && !text.trim().is_empty() && !text.contains("%%%"))?;
        n += 1;
        Some(format!("{} [{more}]", text.trim_end()))
    })?;
    // fewer means the files have changed shape, and a wrong hint is worse than none
    if n < 100 { Err("Couldn't make sense of this version's conversations".into()) } else { Ok((out, n)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(v: &[Mark]) -> Marks {
        v.iter().cloned().collect()
    }

    #[test]
    fn reads_well() {
        let like = |w: &str, n| Mark::Likes(w.into(), n);
        let good = After { sure: set(&[like("Gale", 1), like("Wyll", 1)]), any: set(&[like("Gale", 1), like("Wyll", 1), Mark::Fight]) };
        let bad = After { sure: set(&[like("Gale", -5), Mark::Fight]), any: set(&[like("Gale", -5), Mark::Fight]) };
        assert_eq!(line(&[(None, good.clone(), None)]), "+1 Gale, Wyll | maybe fight");
        assert_eq!(line(&[(Some(10), good.clone(), Some(bad.clone()))]), "DC 10 | pass: +1 Gale, Wyll; maybe fight | fail: -5 Gale; fight");
        // the same words with and without a roll: nothing to say for sure
        assert_eq!(line(&[(None, good, None), (Some(10), bad.clone(), Some(bad))]), "");
    }

    #[test]
    fn flags_by_name() {
        assert_eq!(marks("FactionHostileToPlayerGroupAfterDialog", true), [Mark::Fight]);
        assert_eq!(marks("COL_Morgue_Event_ButcherCancelHostility", true), []);
        assert_eq!(marks("GLO_PaladinOathbreaker_Event_BrokeOath", true), [Mark::Oath(String::new())]);
        assert_eq!(marks("ORI_State_DatingWithWyll", false), [Mark::Love(true, "Wyll".into(), false)]);
        assert_eq!(marks("ORI_State_WasPartneredWithWyll", true), []);
    }

    /// The real thing, in a copy of the folder's shape.
    #[test]
    fn whole_game() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = Path::new(&path);
        let db = crate::db::Db::load(path).unwrap();
        let (_, rest) = crate::places::load(path, &db.common, &db.normal).unwrap();
        let q = crate::quests::load(&rest.paks, &db.common, &Default::default(), &rest.tables, &rest.names);
        let t = std::time::Instant::now();
        let (bytes, n) = make(&Paks::open(&data_folder(path).unwrap()).unwrap(), &q).unwrap();
        println!("{n} answers in {:?}", t.elapsed());
        let old = tree::loca(&rest.paks.read(TEXT).unwrap()).unwrap();
        let new = tree::loca(&bytes).unwrap();
        assert_eq!(old.len(), new.len());
        assert!(old.iter().all(|(k, v)| new[k].starts_with(v.trim_end())));
        assert_eq!(old.iter().filter(|(k, v)| new[*k] != **v).count(), n);
        let has = |a: &str, b: &str| new.values().any(|t| t.starts_with(a) && t.contains(b));
        assert!(has("<i>Attack Lae'zel.</i>", "[+5 Shadowheart | -10 Lae'zel | fight]"));
        assert!(has("Keep the girl. I'll take the power.", "[+5 Astarion | -1 Karlach, Shadowheart | -5 Gale, Wyll]"));
        if let Ok(to) = std::env::var("BG3_LOCA") {
            std::fs::write(to, bytes).unwrap();
        }
    }

    #[test]
    fn on_and_off() {
        let root = std::env::temp_dir().join(format!("bg3-outcomes-{}", std::process::id()));
        let dir = root.join("Data").join("Localization").join("English");
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["Shared.pak", "Gustav.pak", "Localization/English.pak"] {
            std::fs::write(root.join("Data").join(f), "x").unwrap();
        }
        if data_folder(&root).is_some() {
            assert_eq!(state(&root), State::Off);
            std::fs::write(dir.join("english.loca"), "mod").unwrap();
            assert_eq!(state(&root), State::Other);
            remove(&root).unwrap(); // somebody else's stays
            assert_eq!(state(&root), State::Other);
            std::fs::write(dir.join("bg3-outcomes.txt"), "1 1").unwrap();
            assert_eq!(state(&root), State::Old);
            std::fs::write(dir.join("bg3-outcomes.txt"), stamp(&root.join("Data/Localization/English.pak"))).unwrap();
            assert_eq!(state(&root), State::On);
            remove(&root).unwrap();
            assert_eq!(state(&root), State::Off);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
