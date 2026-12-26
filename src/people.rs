//! Everyone who talks: who they are, where they are, and who they have to do
//! with. Nothing here is made up. How people know each other is shown by the
//! lines they say about each other in the game.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};

use crate::bonds::BONDS;
use crate::builds::BUILDS;
use crate::db::{Common, Db, MODULES};
use crate::levelup::{EDGE, line};
use crate::pages::{SEVERAL, heading};
use crate::pak::Paks;
use crate::places::Folk;
use crate::quests::{ACTS, Quests, Said, Talk};
use crate::{App, DIM, GOLD, GOOD, Tab, View, texture};

/// Words in a name that say nothing about who it is.
const TITLES: [&str; 48] = [
    "Steel",
    "Watcher",
    "Flaming",
    "Fist",
    "Lord",
    "Lady",
    "Duke",
    "Grand",
    "Elder",
    "Counsellor",
    "Disciple",
    "General",
    "Mystic",
    "Sentinel",
    "Youth",
    "Auntie",
    "Dream",
    "Master",
    "Captain",
    "Sister",
    "Brother",
    "Father",
    "Mother",
    "Guard",
    "The",
    "Nightwarden",
    "Gauntlet",
    "Kith'rak",
    "Priestess",
    "Apprentice",
    "Merchant",
    "Commander",
    "Archdruid",
    "Sergeant",
    "Inquisitor",
    "Ghustil",
    "Dead",
    "True",
    "Soul",
    "High",
    "Quartermaster",
    "Scout",
    "Goblin",
    "Strange",
    "Young",
    "Old",
    "Doctor",
    "Sir",
];

/// Words that say how two people know each other.
// words that mean "these two have history" (derogatory)
const TIES: [&str; 42] = [
    "father",
    "mother",
    "brother",
    "sister",
    "wife",
    "husband",
    "son",
    "daughter",
    "uncle",
    "aunt",
    "niece",
    "nephew",
    "grandfather",
    "grandmother",
    "parents",
    "child",
    "friend",
    "friends",
    "lover",
    "love",
    "loved",
    "master",
    "apprentice",
    "teacher",
    "mentor",
    "leader",
    "boss",
    "partner",
    "servant",
    "family",
    "kin",
    "comrade",
    "ally",
    "enemy",
    "commander",
    "sibling",
    "twin",
    "patron",
    "queen",
    "betrothed",
    "protege",
    "rival",
];

/// The ones that leave no doubt.
const FAMILY: [&str; 18] = ["father", "mother", "brother", "sister", "wife", "husband", "son", "daughter", "uncle", "aunt", "niece", "nephew", "grandfather", "grandmother", "parents", "sibling", "twin", "betrothed"];

/// Something said about someone.
#[derive(Clone)]
pub struct Quote {
    pub who: String,
    pub about: String,
    pub text: String,
    pub talk: usize,
    /// when you can hear it at the earliest
    pub act: &'static str,
    worth: i32,
}

pub struct Tie {
    pub who: usize,
    /// how many conversations both are in
    pub together: usize,
    pub quote: Option<Quote>,
    /// "father", for the ones that are known, and from which act on
    pub how: &'static str,
    pub act: &'static str,
    worth: i32,
}

#[derive(Default)]
pub struct Character {
    pub name: String,
    pub folk: Folk,
    /// "Fighter", for the people with a class of their own
    pub class: String,
    pub background: String,
    /// the game's own introduction
    pub about: String,
    pub act: &'static str,
    pub companion: bool,
    pub lines: usize,
    pub talks: Vec<usize>,
    pub quests: Vec<usize>,
    pub ties: Vec<Tie>,
    pub quotes: Vec<Quote>,
}

fn said(t: &Talk) -> impl Iterator<Item = &Said> {
    t.parts.iter().flat_map(|p| &p.scene).chain(t.choices.iter().flat_map(|c| c.good.replies.iter().chain(&c.bad.replies)))
}

/// (the word, whether it starts a sentence)
fn words(text: &str) -> Vec<(&str, bool)> {
    let mut out = vec![];
    let mut first = true;
    for w in text.split_whitespace() {
        let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
        let bare = bare.strip_suffix("'s").or(bare.strip_suffix("’s")).unwrap_or(bare);
        if !bare.is_empty() {
            out.push((bare, first));
            first = false;
        }
        if w.ends_with(['.', '!', '?', '-', ':', '*', '"', '…']) {
            first = true;
        }
    }
    out
}

/// How much a line tells about someone it names.
fn worth(text: &str, name: &str) -> i32 {
    let all = words(text);
    let has = |list: &[&str]| all.iter().any(|w| list.contains(&w.0.to_lowercase().as_str()));
    let (family, tie) = (has(&FAMILY), has(&TIES));
    let tells = [" is ", " was ", "'s a", " has ", " had ", " used to "].iter().any(|v| text.contains(&format!("{name}{v}")));
    let mut n = 0;
    n += if family {
        9
    } else if tie {
        5
    } else {
        0
    };
    n += if tells { 4 } else { 0 };
    n += if (45..190).contains(&text.len()) { 3 } else { 0 };
    n -= if text.len() < 25 { 5 } else { 0 };
    n -= if text.starts_with(['*', '(']) || text.contains("...") { 2 } else { 0 };
    n - if text.ends_with('?') { 2 } else { 0 }
}

/// The last of these acts. A camp conversation counts as act 1 in the files, but
/// not if it's about someone from act 2. "" is any time.
fn latest(acts: &[&'static str]) -> &'static str {
    if acts[0].is_empty() {
        return "";
    }
    acts.iter().copied().filter(|a| !a.is_empty()).max_by_key(|a| act_order(a)).unwrap_or("")
}

// an empty act sorts last, like the kid nobody picked, who grew up to be a wizard
pub fn act_order(act: &str) -> usize {
    if act.is_empty() { usize::MAX } else { ACTS.iter().position(|a| *a == act).unwrap_or(usize::MAX) }
}

/// A word that means one person, and whether it's an ordinary word too, like
/// Hope. Those count only inside a sentence.
pub type Names = HashMap<String, (usize, bool)>;

fn names(q: &Quests, all: &[Character]) -> Names {
    let mut owners: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, x) in all.iter().enumerate() {
        for w in x.name.split(' ').filter(|w| w.chars().count() > 2 && w.starts_with(char::is_uppercase) && !TITLES.contains(w)) {
            owners.entry(w).or_default().push(i);
        }
    }
    let lower: HashSet<&str> = q.talks.iter().flat_map(said).flat_map(|s| words(&s.text)).map(|w| w.0).filter(|w| w.starts_with(char::is_lowercase)).collect();
    owners.into_iter().filter(|(_, o)| o.len() == 1).map(|(w, o)| (w.to_string(), (o[0], lower.contains(w.to_lowercase().as_str())))).collect()
}

pub fn build(q: &Quests, folk: &HashMap<String, Folk>, c: &Common) -> (Vec<Character>, Names) {
    let mut all: Vec<Character> = vec![];
    let mut at: HashMap<String, usize> = HashMap::new();
    for (n, t) in q.talks.iter().enumerate() {
        for s in said(t).filter(|s| !matches!(s.who.as_str(), "" | "You" | "They" | "Narrator")) {
            let i = *at.entry(s.who.clone()).or_insert_with(|| {
                all.push(Character { name: s.who.clone(), ..Default::default() });
                all.len() - 1
            });
            all[i].lines += 1;
            if all[i].talks.last() != Some(&n) {
                all[i].talks.push(n);
            }
        }
    }
    for x in &mut all {
        if let Some(f) = folk.get(&x.name) {
            x.folk = f.clone();
        }
        if let Some(o) = c.origins.iter().find(|o| x.name == o.name || x.name.split(' ').next_back() == Some(&o.name)) {
            (x.about, x.background, x.class) = (o.text.clone(), o.background.clone(), o.class.clone());
            for (own, from) in [(&mut x.folk.race, &o.race), (&mut x.folk.icon, &o.icon)] {
                if !from.is_empty() {
                    own.clone_from(from);
                }
            }
        }
        x.companion = BUILDS.iter().any(|b| x.name.ends_with(b.who));
        // where they stand says more than their talks: camp counts as act 1
        x.act = Some(x.folk.act).filter(|a| !a.is_empty()).unwrap_or_else(|| x.talks.iter().map(|t| q.talks[*t].act).filter(|a| !a.is_empty()).min_by_key(|a| act_order(a)).unwrap_or(""));
    }

    let names = names(q, &all);
    let owner = |w: &str, first: bool| names.get(w).filter(|n| !(first && n.1)).map(|n| n.0);
    let mut quotes: Vec<Vec<Quote>> = all.iter().map(|_| vec![]).collect();
    let mut had: HashSet<(usize, &str)> = HashSet::new();
    for (n, t) in q.talks.iter().enumerate() {
        for s in said(t).filter(|s| at.contains_key(&s.who)) {
            // "House of Hope" is a place
            let mut before = "";
            for (w, first) in words(&s.text) {
                let of = std::mem::replace(&mut before, w) == "of";
                let Some(i) = owner(w, first || of) else { continue };
                if all[i].name != s.who && had.insert((i, &s.text)) {
                    quotes[i].push(Quote { who: s.who.clone(), about: all[i].name.clone(), text: s.text.clone(), talk: n, act: latest(&[t.act, all[at[&s.who]].folk.act, all[i].folk.act]), worth: worth(&s.text, w) });
                }
            }
        }
    }

    // quests that name them, or that one of their conversations moves on
    let mut involved: Vec<Vec<usize>> = all.iter().map(|_| vec![]).collect();
    for ((quest, _), ways) in &q.paths {
        for (t, ..) in ways {
            for who in said(&q.talks[*t]).filter_map(|s| at.get(&s.who)) {
                if !all[*who].companion {
                    involved[*who].push(*quest);
                }
            }
        }
    }
    for (n, x) in q.quests.iter().enumerate() {
        for text in x.steps.iter().map(|s| &s.text).chain([&x.title]) {
            for (w, first) in words(text) {
                if let Some(i) = owner(w, first) {
                    involved[i].push(n);
                }
            }
        }
    }
    for (x, mut v) in all.iter_mut().zip(involved) {
        v.retain(|n| !q.quests[*n].title.is_empty() && !q.quests[*n].id.starts_with("HIDDEN"));
        v.sort_by_key(|n| (act_order(q.quests[*n].act), *n));
        v.dedup();
        x.quests = v;
    }

    // ties: conversations they share, and the best line either says about the other
    let mut together: HashMap<(usize, usize), usize> = HashMap::new();
    for t in &q.talks {
        let mut who: Vec<usize> = said(t).filter_map(|s| at.get(&s.who).copied()).collect();
        who.sort();
        who.dedup();
        for (i, a) in who.iter().enumerate() {
            for b in &who[i + 1..] {
                *together.entry((*a, *b)).or_default() += 1;
            }
        }
    }
    let mut best: HashMap<(usize, usize), (Quote, usize)> = HashMap::new();
    for (i, v) in quotes.iter().enumerate() {
        for x in v {
            let j = at[&x.who];
            let b = best.entry((i.min(j), i.max(j))).or_insert_with(|| (x.clone(), 0));
            b.1 += 1;
            if x.worth > b.0.worth {
                b.0 = x.clone();
            }
        }
    }
    // for the ones that are known, the line that says so
    for x in BONDS {
        let Some((a, b)) = at.get(x.a).copied().zip(at.get(x.b).copied()) else { continue };
        let found = q.talks.iter().enumerate().find_map(|(n, t)| said(t).find(|s| s.text.contains(x.proof) && at.contains_key(&s.who)).map(|s| (n, s)));
        if let Some((n, s)) = found {
            let about = if s.who == x.a {
                x.b
            } else if s.who == x.b {
                x.a
            } else {
                x.a
            };
            let quote = Quote { who: s.who.clone(), about: about.into(), text: s.text.clone(), talk: n, act: latest(&[x.act, q.talks[n].act]), worth: 40 };
            best.insert((a.min(b), a.max(b)), (quote, 1));
        }
    }
    let known = BONDS.iter().filter_map(|x| at.get(x.a).copied().zip(at.get(x.b).copied())).map(|(a, b)| (a.min(b), a.max(b)));
    let pairs: HashSet<(usize, usize)> = known.chain(together.keys().chain(best.keys()).copied()).collect();
    let mut ties: Vec<Vec<Tie>> = all.iter().map(|_| vec![]).collect();
    for (a, b) in pairs {
        let n = together.get(&(a, b)).copied().unwrap_or(0);
        let quote = best.get(&(a, b));
        let mut w = quote.map_or(0, |(x, times)| x.worth * 3 + (*times).min(12) as i32) + (n.min(8) * 3) as i32;
        // companions have something to say about everyone
        if all[a].companion != all[b].companion {
            w -= 14;
        }
        let known = BONDS.iter().find(|x| (x.a == all[a].name && x.b == all[b].name) || (x.b == all[a].name && x.a == all[b].name));
        if known.is_some() {
            w += 1000;
        }
        if w > 8 {
            for (x, y) in [(a, b), (b, a)] {
                let how = known.map_or("", |k| if k.a == all[x].name { k.b_is } else { k.a_is });
                ties[x].push(Tie { who: y, together: n, quote: quote.map(|x| x.0.clone()), how, act: known.map_or("", |k| k.act), worth: w });
            }
        }
    }
    for (i, (mut t, mut v)) in ties.into_iter().zip(quotes).enumerate() {
        t.sort_by_key(|t| (std::cmp::Reverse(t.worth), t.who));
        t.truncate(12);
        v.sort_by_key(|x| (std::cmp::Reverse(x.worth), x.talk));
        // a few from each person
        let mut had: HashMap<String, usize> = HashMap::new();
        v.retain(|x| {
            let n = had.entry(x.who.clone()).or_default();
            *n += 1;
            *n <= 2 && x.worth > 0
        });
        v.truncate(24);
        (all[i].ties, all[i].quotes) = (t, v);
    }
    (all, names)
}

/// Faces, read one by one as they're shown.
#[derive(Default)]
pub struct Faces {
    paks: Vec<Paks>,
    had: RefCell<HashMap<String, Option<TextureHandle>>>,
}

impl Faces {
    pub fn open(data: PathBuf) -> Faces {
        let paks = ["Shared.pak", "Gustav_Textures.pak", "Gustav.pak", "GustavX.pak"].iter().filter_map(|p| Paks::pick(&data.join(p), |n| n.contains("/GUI/Assets/Portraits/")).ok()).collect();
        Faces { paks, had: Default::default() }
    }

    fn get(&self, ctx: &egui::Context, icon: &str) -> Option<TextureHandle> {
        if icon.is_empty() {
            return None;
        }
        self.had
            .borrow_mut()
            .entry(icon.into())
            .or_insert_with(|| {
                let names: Vec<String> = MODULES.iter().rev().map(|m| format!("Mods/{m}/GUI/Assets/Portraits/{icon}.DDS")).chain([format!("Public/Game/GUI/Assets/Portraits/{icon}.DDS")]).collect();
                let b = names.iter().find_map(|n| self.paks.iter().rev().find_map(|p| p.read(n).ok()))?;
                let l = texture::dds(&b).ok().map(|mut t| t.levels.swap_remove(0)).or_else(|| texture::bc7(&b).ok())?;
                let px = l.px.iter().map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect();
                Some(ctx.load_texture(icon, egui::ColorImage::new([l.w, l.h], px), egui::TextureOptions::LINEAR))
            })
            .clone()
    }
}

impl Character {
    /// "Master of the House · Tiefling · Level 12"
    pub fn facts(&self) -> String {
        let level = self.folk.level.parse::<i32>().ok().filter(|l| *l > 0 && !self.companion).map(|l| format!("Level {l}")).unwrap_or_default();
        [self.folk.title.as_str(), &self.folk.race, &self.class, &level].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
    }
}

impl App {
    /// Whether something from this act can be shown without spoiling a later one.
    // spoiler police. badge number 57
    fn reached(&self, act: &str) -> bool {
        self.spoilers || act_order(act) <= act_order(self.act)
    }

    fn known(&self, t: &Tie) -> bool {
        if t.how.is_empty() { t.quote.as_ref().is_none_or(|s| self.reached(s.act)) } else { self.reached(t.act) }
    }

    /// Their portrait, or their first letter when the game has none.
    // no portrait? you get a letter. B for Barcus. be brave, B
    fn face(&self, ui: &mut Ui, x: &Character, h: f32) {
        let pic = self.faces.as_ref().and_then(|f| f.get(ui.ctx(), &x.folk.icon));
        let ratio = pic.as_ref().map_or(0.78, |t| (t.resolution_vec2().x / t.resolution_vec2().y).clamp(0.5, 1.2));
        let (rect, _) = ui.allocate_exact_size(vec2(h * ratio, h), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 3.0, Color32::from_rgb(46, 30, 28));
        match pic {
            Some(t) => {
                p.image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                p.text(rect.center(), Align2::CENTER_CENTER, x.name.chars().next().unwrap_or(' '), FontId::proportional(h * 0.5), Color32::from_rgb(244, 222, 180));
            }
        }
        p.rect_stroke(rect, 3.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
    }

    /// The card that shows when you point at someone.
    pub fn person_card(&self, ui: &mut Ui, q: &Quests, x: &Character) {
        ui.set_max_width(400.0);
        ui.horizontal(|ui| {
            self.face(ui, x, 72.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(&x.name).size(17.0).strong().color(Color32::from_rgb(244, 222, 180)));
                let facts = x.facts();
                if !facts.is_empty() {
                    ui.label(RichText::new(facts).small().color(DIM));
                }
                if !x.folk.area.is_empty() && self.reached(x.folk.act) {
                    ui.label(RichText::new(format!("{}, {}", x.folk.area, x.folk.act)).small().color(GOLD));
                }
            });
        });
        ui.separator();
        if !x.about.is_empty() {
            ui.label(&x.about);
        }
        let open: Vec<&Tie> = x.ties.iter().filter(|t| self.known(t)).collect();
        for t in open.iter().filter(|t| !t.how.is_empty()).take(5) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(&q.people[t.who].name).strong().color(GOLD));
                ui.label(t.how);
            });
        }
        let known: Vec<&str> = open.iter().filter(|t| t.how.is_empty()).take(4).map(|t| q.people[t.who].name.as_str()).collect();
        if !known.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(if open.iter().any(|t| !t.how.is_empty()) { "Also has to do with" } else { "Has to do with" }).color(DIM));
                ui.label(known.join(", "));
            });
        }
        if x.about.is_empty() {
            for s in x.quotes.iter().filter(|s| self.reached(s.act)).take(2) {
                ui.label(RichText::new(format!("\"{}\"", s.text)).italics());
                ui.label(RichText::new(format!("{}, about {}", s.who, x.name)).small().color(DIM));
            }
        }
        ui.label(RichText::new("Click to read more").small().color(DIM));
    }

    /// Someone's name: point at it for the card, click it for the page.
    pub fn person_link(&mut self, ui: &mut Ui, q: &Quests, name: &str, text: RichText) {
        let Some(n) = q.person(name) else {
            ui.label(text);
            return;
        };
        if ui.link(text).on_hover_ui(|ui| self.person_card(ui, q, &q.people[n])).clicked() {
            self.visit(Tab::Quests, |o| (o.view, o.person) = (View::People, Some(name.into())));
        }
    }

    /// People in a quest or a conversation, as a row of faces.
    pub fn people_row(&mut self, ui: &mut Ui, q: &Quests, all: &[usize]) {
        // as many as fit in a row, sharing its width
        let (gap, wide) = (8.0, ui.available_width());
        let each = (((wide + gap) / (180.0 + gap)) as usize).clamp(1, 8);
        let width = ((wide - gap * (each - 1) as f32) / each as f32).min(240.0);
        for row in all.chunks(each) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, gap);
                for n in row {
                    let x = &q.people[*n];
                    let r = ui
                        .scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
                            egui::Frame::new().fill(Color32::from_rgb(34, 28, 26)).stroke(Stroke::new(1.0, EDGE)).corner_radius(4.0).inner_margin(6.0).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.set_width(width - 14.0);
                                    self.face(ui, x, 40.0);
                                    ui.vertical(|ui| {
                                        ui.add(egui::Label::new(RichText::new(&x.name).color(GOLD)).truncate().selectable(false));
                                        ui.add(egui::Label::new(RichText::new(x.facts()).small().color(DIM)).truncate().selectable(false));
                                    });
                                });
                            });
                        })
                        .response;
                    if r.on_hover_ui(|ui| self.person_card(ui, q, x)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.visit(Tab::Quests, |o| (o.view, o.person) = (View::People, Some(x.name.clone())));
                    }
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
    }

    fn quote(&mut self, ui: &mut Ui, db: &Db, q: &Quests, s: &Quote) {
        ui.horizontal_wrapped(|ui| self.rich(ui, db, q, &format!("\"{}\"", s.text), None, |t| t.italics()));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            self.person_link(ui, q, &s.who, RichText::new(&s.who).size(12.5));
            ui.label(RichText::new(format!("about {}", s.about)).size(12.5).color(DIM));
            let act = s.act;
            let from = if act.is_empty() { "· open the conversation".to_string() } else { format!("· {act}, open the conversation") };
            if ui.link(RichText::new(from).size(12.5).color(DIM)).clicked() {
                self.visit(Tab::Quests, |o| (o.view, o.talk) = (View::Talks, s.talk));
                self.seek = Some((format!("{}: {}", s.who, s.text), false));
            }
        });
    }

    pub fn person_page(&mut self, ui: &mut Ui, db: &Db, q: &Quests) {
        let Some(x) = self.open.person.as_ref().and_then(|n| q.person(n)).map(|n| &q.people[n]) else {
            self.nothing(ui, db, "someone");
            return;
        };
        egui::Frame::new().fill(Color32::from_rgb(24, 20, 19)).stroke(Stroke::new(1.0, EDGE)).corner_radius(6.0).inner_margin(18.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                self.face(ui, x, 128.0);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&x.name).size(25.0).strong().color(Color32::from_rgb(244, 222, 180)));
                    ui.label(RichText::new(x.facts()).color(DIM));
                    if !x.background.is_empty() {
                        ui.label(format!("Background: {}", x.background));
                    }
                    if !x.folk.area.is_empty() && self.reached(x.folk.act) {
                        ui.label(RichText::new(format!("{}, {}", x.folk.area, x.folk.act)).color(GOLD));
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let size = vec2(110.0, 28.0);
                        if let Some((m, at)) = x.folk.map.zip(x.folk.at).filter(|_| self.reached(x.folk.act))
                            && ui.add(egui::Button::new("Show on map").min_size(size)).clicked()
                        {
                            self.visit(Tab::Maps, |o| (o.map, o.spot) = (m as usize, Some(at)));
                        }
                        if db.normal.creatures.iter().any(|c| c.id == x.folk.stats && c.name == x.name) && ui.add(egui::Button::new("Combat stats").min_size(size)).clicked() {
                            self.visit(Tab::Creatures, |o| o.creature = Some((x.folk.stats.clone(), x.name.clone())));
                        }
                        if let Some(n) = BUILDS.iter().position(|b| x.companion && x.name.ends_with(b.who))
                            && ui.add(egui::Button::new("Build").min_size(size)).clicked()
                        {
                            self.visit(Tab::Builds, |o| o.build = n);
                        }
                        self.pin_button(ui, db);
                    });
                });
            });
            line(ui);
            let mut flow = self.flow(ui, db, 400.0, 3);
            if !x.about.is_empty() {
                flow.part(ui, |ui| {
                    ui.add_space(12.0);
                    ui.label(crate::pages::lit(RichText::new(&x.about), self.sought(&x.about)));
                });
            }

            let later = |app: &App, s: &Quote| !app.reached(s.act);
            let ties: Vec<&Tie> = x.ties.iter().filter(|t| self.known(t)).collect();
            let mut hidden = x.ties.len() - ties.len();
            for (n, t) in ties.into_iter().enumerate() {
                flow.part(ui, |ui| {
                    if n == 0 {
                        heading(ui, "Family, friends and enemies");
                        ui.add_space(2.0);
                    }
                    ui.horizontal_top(|ui| {
                        self.face(ui, &q.people[t.who], 46.0);
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                let other = &q.people[t.who];
                                self.person_link(ui, q, &other.name, RichText::new(&other.name).size(15.0).strong().color(GOLD));
                                if !t.how.is_empty() {
                                    ui.label(RichText::new(t.how).size(15.0).color(GOOD));
                                }
                                if t.together > 0 {
                                    ui.label(RichText::new(format!("in {} conversation{} together", t.together, if t.together == 1 { "" } else { "s" })).size(12.5).color(DIM));
                                }
                            });
                            // a tie can be known before the best line about it
                            if let Some(s) = t.quote.as_ref().filter(|s| self.reached(s.act)) {
                                self.quote(ui, db, q, s);
                            }
                        });
                    });
                    ui.add_space(6.0);
                });
            }
            let shown: HashSet<&str> = x.ties.iter().filter_map(|t| t.quote.as_ref()).map(|s| s.text.as_str()).collect();
            let rest: Vec<&Quote> = x.quotes.iter().filter(|s| !shown.contains(s.text.as_str())).collect();
            let (open, shut): (Vec<&Quote>, Vec<&Quote>) = rest.into_iter().partition(|s| !later(self, s));
            hidden += shut.len();
            for (n, s) in open.iter().take(8).enumerate() {
                flow.part(ui, |ui| {
                    if n == 0 {
                        heading(ui, "What others say about them");
                    }
                    self.quote(ui, db, q, s);
                    ui.add_space(4.0);
                });
            }
            if hidden > 0 {
                flow.part(ui, |ui| {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{hidden} more could spoil later acts, so they're hidden. You're in {}, set on Home.", self.act.to_lowercase())).color(DIM));
                        if ui.link("Show spoilers").clicked() {
                            self.spoilers = true;
                        }
                    });
                });
            }

            if !x.quests.is_empty() {
                flow.part(ui, |ui| {
                    heading(ui, "Quests they're part of");
                    for n in x.quests.iter().take(14) {
                        let y = &q.quests[*n];
                        ui.horizontal(|ui| {
                            if ui.link(&y.title).clicked() {
                                self.visit(Tab::Quests, |o| (o.view, o.quest) = (View::Quests, Some(y.id.clone())));
                            }
                            ui.label(RichText::new(if y.act.is_empty() { SEVERAL } else { y.act }).size(12.5).color(DIM));
                        });
                    }
                });
            }
            flow.part(ui, |ui| {
                heading(ui, "Conversations");
                for t in x.talks.iter().take(6) {
                    self.talk_link(ui, q, *t);
                }
                if x.talks.len() > 6 {
                    egui::CollapsingHeader::new(format!("{} more", x.talks.len() - 6)).id_salt(("talks", &x.name)).show(ui, |ui| {
                        for t in &x.talks[6..] {
                            self.talk_link(ui, q, *t);
                        }
                    });
                }
            });
            flow.finish(ui);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_in_sentences() {
        assert_eq!(words("Godsdammit, Zevlor. Hope's gone"), [("Godsdammit", true), ("Zevlor", false), ("Hope", true), ("gone", false)]);
        assert!(worth("Isobel is my daughter, and I will have her back.", "Isobel") > worth("Isobel. There you are, finally, at the old inn.", "Isobel"));
    }

    /// Needs the game: BG3_PATH=... cargo test
    #[test]
    fn knows_who_is_who() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let db = Db::load(path).unwrap();
        let ids = db.normal.items.iter().map(|i| i.id.clone()).collect();
        let (_, rest) = crate::places::load(path, &db.common, &db.normal).unwrap();
        let q = crate::quests::load(&rest.paks, &db.common, &ids, &rest.tables, &rest.names);
        let t = std::time::Instant::now();
        let all = build(&q, &rest.folk, &db.common).0;
        println!("{} people in {:?}", all.len(), t.elapsed());
        let get = |n: &str| all.iter().find(|p| p.name == n).unwrap_or_else(|| panic!("no {n}"));
        for n in ["Zevlor", "Mayrina", "Isobel", "Wulbren Bongle", "Raphael", "Astarion", "Nightwarden Minthara", "Auntie Ethel", "Volo", "Hope"] {
            let p = get(n);
            println!("## {n} | {} | {} {} | bg {} | {}", p.facts(), p.folk.area, p.folk.act, p.background, p.about);
            for t in &p.ties {
                println!("   {} x{} {:?}", all[t.who].name, t.together, t.quote.as_ref().map(|s| format!("{}: {}", s.who, s.text)));
            }
            println!("   quests {:?}", p.quests.iter().take(6).map(|n| &q.quests[*n].title).collect::<Vec<_>>());
        }
        assert!(get("Astarion").companion && !get("Astarion").about.is_empty() && get("Astarion").class == "Rogue");
        // every bond is about people who are in the game, and really said there
        for x in BONDS {
            let journal = q.quests.iter().flat_map(|y| &y.steps).any(|s| s.text.contains(x.proof));
            assert!(journal || q.talks.iter().flat_map(said).any(|s| s.text.contains(x.proof)), "nobody says {:?}", x.proof);
            let (a, b) = (get(x.a), get(x.b));
            assert!(a.ties.iter().any(|t| all[t.who].name == x.b && t.how == x.b_is), "{} lacks {}", x.a, x.b);
            assert!(b.ties.iter().any(|t| all[t.who].name == x.a && t.how == x.a_is), "{} lacks {}", x.b, x.a);
        }
        // nothing about act 2 people passes for act 1
        for t in all.iter().flat_map(|x| &x.ties).filter_map(|t| t.quote.as_ref()) {
            let from = q.talks[t.talk].act;
            assert!(from.is_empty() || act_order(t.act) >= act_order(from), "{} is from {}", t.text, q.talks[t.talk].act);
        }
        assert!(get("Isobel").quotes.iter().all(|s| act_order(s.act) >= act_order("Act 2")));
        let knows = |a: &str, b: &str| get(a).ties.iter().any(|t| all[t.who].name == b);
        assert!(knows("Wulbren Bongle", "Barcus Wroot") && knows("Isobel", "Ketheric Thorm"));
    }
}
