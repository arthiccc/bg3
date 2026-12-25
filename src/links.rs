//! Names inside texts: people, places, items and creatures become links, with
//! the same cards that show everywhere else.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use eframe::egui::{Color32, RichText, Ui};

use crate::db::{Db, Rarity};
use crate::pages::{kind_of, rarity_color};
use crate::quests::Quests;
use crate::{App, DIM, Tab, View};

const PERSON: Color32 = Color32::from_rgb(238, 205, 140);
const PLACE: Color32 = Color32::from_rgb(130, 200, 190);
const CREATURE: Color32 = Color32::from_rgb(224, 172, 140);

/// Names of areas and maps that are ordinary words, or say nothing about where.
// place names so vague that linking them would start a fight
const VAGUE: [&str; 13] = ["Campsite", "Camp", "Basement", "Attic", "Forest", "Wilderness", "Foundation", "Jungle", "Refectory", "Submersible", "Upper City", "Camp Farm", "Under Chamber"];

#[derive(Clone, PartialEq, Debug)]
pub enum Target {
    Person(usize),
    Item(String),
    Creature(String, String),
    /// map, where on it, what it's called there
    Place(usize, Option<(i32, i32)>, String),
}

struct Phrase {
    words: Vec<String>,
    /// "mind flayer" is fine for the Mind Flayer, "a note" isn't A Note
    exact: bool,
    to: Target,
}

type Parts = Rc<Vec<(String, Option<Target>)>>;

#[derive(Default)]
pub struct Links {
    /// by first word, lower case, longest first
    phrases: HashMap<String, Vec<Phrase>>,
    /// single names: who, and whether it's also an ordinary word
    names: HashMap<String, (usize, bool)>,
    done: RefCell<HashMap<(usize, String), Parts>>,
}

/// (start, end, starts a sentence) of every word, without "'s"
// chops sentences into words with a tiny axe
fn tokens(s: &str) -> Vec<(usize, usize, bool)> {
    let mut out = vec![];
    let mut first = true;
    let mut from = None;
    let ends = s.char_indices().chain([(s.len(), ' ')]);
    for (i, c) in ends {
        if c.is_alphanumeric() || (from.is_some() && matches!(c, '\'' | '’' | '-') && s[i + c.len_utf8()..].starts_with(char::is_alphanumeric)) {
            from.get_or_insert(i);
            continue;
        }
        if let Some(a) = from.take() {
            let w = &s[a..i];
            let b = if let Some(w) = w.strip_suffix("'s").or(w.strip_suffix("’s")) { a + w.len() } else { i };
            out.push((a, b, first));
            first = false;
        }
        if matches!(c, '.' | '!' | '?' | ':' | '"' | '*' | '…') {
            first = true;
        }
    }
    out
}

fn split(name: &str) -> Vec<String> {
    tokens(name).into_iter().map(|(a, b, _)| name[a..b].to_string()).collect()
}

impl Links {
    pub fn new(db: &Db, q: &Quests) -> Links {
        let mut l = Links { names: q.names.clone(), ..Default::default() };
        // the first one to claim a name keeps it
        for (n, p) in q.people.iter().enumerate() {
            if split(&p.name).len() > 1 {
                l.add(&p.name, true, Target::Person(n));
            }
        }
        if let Some(p) = &db.places {
            // an area is where most of what's in it is
            let mut areas: HashMap<(&str, u16), Vec<(i32, i32)>> = HashMap::new();
            for x in &p.places {
                if let Some((m, at)) = x.map.zip(x.at).filter(|_| !x.area.contains([',', '-'])) {
                    areas.entry((x.area.trim(), m)).or_default().push(at);
                }
            }
            let mut areas: Vec<_> = areas.into_iter().filter(|(k, v)| !k.0.is_empty() && v.len() > 8).collect();
            areas.sort_by_key(|(k, v)| (std::cmp::Reverse(v.len()), k.1));
            for ((name, m), mut v) in areas {
                let n = v.len() / 2;
                v.sort_by_key(|a| a.0);
                let x = v[n].0;
                v.sort_by_key(|a| a.1);
                let z = v[n].1;
                // the thing nearest to the middle, so it isn't in the sea
                let at = v.into_iter().min_by_key(|a| (a.0 - x).pow(2) + (a.1 - z).pow(2));
                l.place(name, m as usize, at);
            }
            for (m, map) in p.maps.iter().enumerate() {
                for (name, at) in &map.waypoints {
                    l.place(name, m, Some((at[0] as i32, at[1] as i32)));
                }
                if !map.name.contains(" - ") && !map.name.starts_with("Room") {
                    l.place(&map.name, m, None);
                }
            }
        }
        for i in db.normal.items.iter().filter(|i| !i.spare) {
            let n = split(&i.name).len();
            let to = Target::Item(i.id.clone());
            // "the Blood of Lathander" is The Blood of Lathander
            if let Some(short) = i.name.strip_prefix("The ").filter(|s| s.contains(' ')) {
                l.add(short, true, to.clone());
            }
            if n > 1 || (i.rarity > Rarity::Common && i.name.len() > 5) {
                l.add(&i.name, true, to);
            }
        }
        // quest markers last: many are named after a person or a thing
        for (m, map) in db.places.iter().flat_map(|p| p.maps.iter().enumerate()) {
            for (name, _, at) in map.quests.iter().filter(|x| !x.0.contains("%%%")) {
                let words = split(name);
                if words.len() > 1 && !words.last().is_some_and(|w| l.names.contains_key(w)) {
                    l.add(name, true, Target::Place(m, Some((at[0] as i32, at[1] as i32)), name.clone()));
                }
            }
        }
        for c in db.normal.creatures.iter().filter(|c| !c.unnamed && !c.name.starts_with("Dead ") && split(&c.name).len() > 1) {
            l.add(&c.name, false, Target::Creature(c.id.clone(), c.name.clone()));
        }
        for v in l.phrases.values_mut() {
            v.sort_by_key(|p| std::cmp::Reverse(p.words.len()));
        }
        l
    }

    fn place(&mut self, name: &str, map: usize, at: Option<(i32, i32)>) {
        if VAGUE.contains(&name) {
            return;
        }
        let to = Target::Place(map, at, name.to_string());
        // "the Risen Road" is The Risen Road
        if let Some(short) = name.strip_prefix("The ").filter(|s| s.contains(' ')) {
            self.add(short, true, to.clone());
        }
        self.add(name, true, to);
    }

    fn add(&mut self, name: &str, exact: bool, to: Target) {
        let words = split(name);
        let Some(first) = words.first().map(|w| w.to_lowercase()) else { return };
        let v = self.phrases.entry(first).or_default();
        if !v.iter().any(|p| p.words == words) {
            v.push(Phrase { words, exact, to });
        }
    }

    /// The text in pieces, some of which lead somewhere. A quest's own map
    /// markers count too, also as "the helm".
    pub fn parts(&self, db: &Db, q: &Quests, text: &str, quest: Option<usize>) -> Parts {
        let key = (quest.unwrap_or(usize::MAX), text.to_string());
        if let Some(p) = self.done.borrow().get(&key) {
            return p.clone();
        }
        let marks = quest.map(|n| markers(db, &q.quests[n].id)).unwrap_or_default();
        let all = tokens(text);
        let mut out: Vec<(String, Option<Target>)> = vec![];
        let (mut i, mut from) = (0, 0);
        while i < all.len() {
            let word = |k: usize| &text[all[k].0..all[k].1];
            let fits = |words: &[String], exact: bool| {
                i + words.len() <= all.len()
                    && words.iter().enumerate().all(|(k, w)| if exact { word(i + k) == w || (k == 0 && all[i].2 && word(i).eq_ignore_ascii_case(w)) } else { word(i + k).trim_end_matches('s').eq_ignore_ascii_case(w.trim_end_matches('s')) })
                    // only words next to each other
                    && (1..words.len()).all(|k| text[all[i + k - 1].1..all[i + k].0].chars().all(|c| c == ' '))
            };
            let own = || {
                marks.iter().find_map(|(name, map, at)| {
                    let words = split(name);
                    let to = Target::Place(*map, Some(*at), name.clone());
                    if fits(&words, false) {
                        return Some((words.len(), to));
                    }
                    // "the grove" in a quest that marks the Emerald Grove
                    let last = words.last().filter(|w| w.len() > 3)?;
                    (i > 0 && word(i - 1).eq_ignore_ascii_case("the") && word(i).eq_ignore_ascii_case(last)).then_some((1, to))
                })
            };
            let phrase = || self.phrases.get(&word(i).to_lowercase()).and_then(|v| v.iter().find(|p| fits(&p.words, p.exact))).map(|p| (p.words.len(), p.to.clone()));
            let name = || {
                let (who, plain) = self.names.get(word(i))?;
                let of = i > 0 && word(i - 1) == "of";
                (!plain || (!all[i].2 && !of)).then_some((1, Target::Person(*who)))
            };
            match phrase().or_else(name).or_else(own) {
                Some((n, to)) => {
                    if all[i].0 > from {
                        out.push((text[from..all[i].0].to_string(), None));
                    }
                    from = all[i + n - 1].1;
                    out.push((text[all[i].0..from].to_string(), Some(to)));
                    i += n;
                }
                None => i += 1,
            }
        }
        if from < text.len() {
            out.push((text[from..].to_string(), None));
        }
        let out = Rc::new(out);
        self.done.borrow_mut().insert(key, out.clone());
        out
    }
}

/// A quest's map markers: (name, map, where)
pub fn markers(db: &Db, id: &str) -> Vec<(String, usize, (i32, i32))> {
    let mut out: Vec<(String, usize, (i32, i32))> = vec![];
    for (m, map) in db.places.iter().flat_map(|p| p.maps.iter().enumerate()) {
        for (text, _, at) in map.quests.iter().filter(|x| x.1 == id && !x.0.is_empty() && !x.0.contains("%%%")) {
            if !out.iter().any(|s| s.0 == *text) {
                out.push((text.clone(), m, (at[0] as i32, at[1] as i32)));
            }
        }
    }
    out
}

impl App {
    /// Text with links in it. Goes into a wrapping row.
    pub fn rich(&mut self, ui: &mut Ui, db: &Db, q: &Quests, text: &str, quest: Option<usize>, look: impl Fn(RichText) -> RichText) -> Option<eframe::egui::Response> {
        if self.links.is_none() && db.places.is_some() {
            self.links = Some(Links::new(db, q));
        }
        let Some(parts) = self.links.as_ref().map(|l| l.parts(db, q, text, quest)) else {
            return Some(ui.label(look(RichText::new(text))));
        };
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut first = None;
        for (s, to) in parts.iter() {
            let r = match to {
                None => ui.label(look(RichText::new(s))),
                Some(to) => self.link_to(ui, db, q, look(RichText::new(s)), to),
            };
            first.get_or_insert(r);
        }
        first
    }

    fn link_to(&mut self, ui: &mut Ui, db: &Db, q: &Quests, text: RichText, to: &Target) -> eframe::egui::Response {
        match to {
            Target::Person(n) => {
                let x = &q.people[*n];
                let r = ui.link(text.color(PERSON)).on_hover_ui(|ui| self.person_card(ui, q, x));
                if r.clicked() {
                    self.visit(Tab::Quests, |o| (o.view, o.person) = (View::People, Some(x.name.clone())));
                }
                r
            }
            Target::Item(id) => {
                let rules = db.rules(self.f.honour);
                let Some(i) = rules.item_at.get(id).map(|i| &rules.items[*i]) else { return ui.label(text) };
                let r = ui.link(text.color(rarity_color(i.rarity).gamma_multiply(1.0))).on_hover_ui(|ui| self.item_tip(ui, db, i));
                if r.clicked() {
                    self.f.kind = kind_of(i);
                    self.visit(Tab::Items, |o| o.item = Some(i.id.clone()));
                }
                r
            }
            Target::Creature(id, name) => {
                let r = ui.link(text.color(CREATURE)).on_hover_ui(|ui| {
                    ui.label(RichText::new(name).size(15.0).strong().color(CREATURE));
                    if let Some(c) = db.rules(self.f.honour).creatures.iter().find(|c| c.id == *id && c.name == *name) {
                        ui.label(format!("{} HP", c.hp));
                        let weak: Vec<String> = c.resistances.iter().map(|(d, how)| format!("{d}: {}", how.to_lowercase())).collect();
                        if !weak.is_empty() {
                            ui.label(RichText::new(weak.join(", ")).small().color(DIM));
                        }
                    }
                    ui.label(RichText::new("Click for its stats").small().color(DIM));
                });
                if r.clicked() {
                    self.visit(Tab::Creatures, |o| o.creature = Some((id.clone(), name.clone())));
                }
                r
            }
            Target::Place(m, at, name) => {
                let r = ui.link(text.color(PLACE)).on_hover_ui(|ui| {
                    ui.label(RichText::new(name).size(15.0).strong().color(PLACE));
                    if let Some(map) = db.places.as_ref().and_then(|p| p.maps.get(*m)) {
                        let place = if map.name == *name { map.act.to_string() } else { format!("{}, {}", map.name, map.act) };
                        ui.label(RichText::new(match at {
                            Some((x, y)) => format!("{place} (X {x}, Y {y})"),
                            None => place,
                        }).small().color(DIM));
                    }
                    ui.label(RichText::new("Click to see it on the map").small().color(DIM));
                });
                if r.clicked() {
                    self.visit(Tab::Maps, |o| (o.map, o.spot) = (*m, *at));
                }
                r
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_a_text() {
        let s = "Raphael's House of Hope. Lae'zel left!";
        let v: Vec<(&str, bool)> = tokens(s).into_iter().map(|(a, b, f)| (&s[a..b], f)).collect();
        assert_eq!(v, [("Raphael", true), ("House", false), ("of", false), ("Hope", false), ("Lae'zel", true), ("left", false)]);
    }

    /// Needs the game: BG3_PATH=... cargo test
    #[test]
    fn quest_texts_lead_somewhere() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let mut db = Db::load(path).unwrap();
        let ids = db.normal.items.iter().map(|i| i.id.clone()).collect();
        let (p, rest) = crate::places::load(path, &db.common, &db.normal).unwrap();
        let mut q = crate::quests::load(&rest.paks, &db.common, &ids, &rest.tables, &rest.names);
        q.find_people(&rest.folk, &db.common);
        db.add_places(p);
        let l = Links::new(&db, &q);
        let to = |quest: &str, text: &str| -> Vec<(String, Target)> { l.parts(&db, &q, text, q.quest(quest)).iter().filter_map(|(s, t)| Some((s.clone(), t.clone()?))).collect() };
        let place = |v: &[(String, Target)], s: &str| v.iter().any(|x| x.0 == s && matches!(x.1, Target::Place(..)));
        let person = |v: &[(String, Target)], s: &str| v.iter().any(|x| x.0 == s && matches!(x.1, Target::Person(_)));
        let v = to("TUT_NautiloidEscape", "We met a githyanki named Lae'zel. She told us to reach the helm.");
        assert!(person(&v, "Lae'zel") && place(&v, "helm"), "{v:?}");
        let v = to("", "The Orphic Hammer is in Raphael's Archive. Go to Moonrise Towers, on the Risen Road.");
        assert!(v.iter().any(|x| x.0 == "Orphic Hammer" && matches!(x.1, Target::Item(_))) && person(&v, "Raphael") && place(&v, "Moonrise Towers") && place(&v, "Risen Road"), "{v:?}");
        // how much of the journal has something to click, and what
        let (mut texts, mut with, mut count) = (0, 0, HashMap::new());
        for (n, x) in q.quests.iter().enumerate() {
            for s in x.steps.iter().filter(|s| !s.text.is_empty()) {
                let parts = l.parts(&db, &q, &s.text, Some(n));
                assert_eq!(parts.iter().map(|p| p.0.as_str()).collect::<String>(), s.text);
                texts += 1;
                with += parts.iter().any(|p| p.1.is_some()) as usize;
                for (s, t) in parts.iter().filter_map(|(s, t)| Some((s, t.as_ref()?))) {
                    let kind = match t { Target::Person(_) => "person", Target::Item(_) => "item", Target::Creature(..) => "creature", Target::Place(..) => "place" };
                    *count.entry((kind, s.clone())).or_insert(0) += 1;
                }
            }
        }
        println!("{with} of {texts} entries");
        let mut v: Vec<_> = count.into_iter().collect();
        v.sort_by_key(|x| (x.0.0, std::cmp::Reverse(x.1)));
        for k in ["person", "item", "creature", "place"] {
            println!("{k}: {:?}", v.iter().filter(|x| x.0.0 == k).take(70).map(|x| (x.0.1.as_str(), x.1)).collect::<Vec<_>>());
        }
        assert!(with * 10 > texts * 6);
        assert!(!v.iter().any(|x| x.0.0 == "place" && matches!(x.0.1.as_str(), "Lae'zel" | "Mayrina" | "Halsin")));
    }
}
