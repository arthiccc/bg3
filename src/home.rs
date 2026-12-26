//! Finding your way around: the start page, the search over everything, and
//! pinned and recent pages.
//!
//! A page is written down as a key like "Items/WPN_Longsword", which still means
//! the same thing after a restart or a game update.

use std::sync::Arc;

use eframe::egui::{self, Color32, Key, Modifiers, RichText, Ui, vec2};

use crate::builds::BUILDS;
use crate::db::{Db, Rarity, Rules};
use crate::fuzzy::Index;
use crate::puzzles::PUZZLES;
use crate::pages::{kind_of, rarity_color};
use crate::places::Places;
use crate::{App, DIM, GOLD, Kind, Tab, View, essentials, search};

const RECENT: usize = 12;
const PLAIN: Color32 = Color32::from_gray(225);

/// What a key points at, for lists.
pub struct Card {
    pub name: String,
    pub icon: String,
    pub note: String,
    pub color: Color32,
}

fn card(name: &str, icon: &str, note: String, color: Color32) -> Option<Card> {
    Some(Card { name: name.into(), icon: icon.into(), note, color })
}

fn join(a: &str, b: &str) -> String {
    [a, b].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

pub fn describe(db: &Db, r: &Rules, key: &str) -> Option<Card> {
    let (tab, id) = key.split_once('/')?;
    match tab {
        "Items" => {
            let i = &r.items[*r.item_at.get(id)?];
            card(&i.name, &i.icon, i.group.clone(), rarity_color(i.rarity))
        }
        "Spells" => {
            let s = &r.spells[*r.spell_at.get(id)?];
            card(&s.name, &s.icon, "Spell or action".into(), PLAIN)
        }
        "Creatures" => {
            let (id, name) = id.split_once('/')?;
            let c = r.creatures.iter().find(|c| c.id == id && c.name == name)?;
            card(&c.name, "", format!("Creature · {} HP", c.hp), PLAIN)
        }
        "Classes" => {
            let (class, sub) = id.split_once('/').unwrap_or((id, ""));
            let c = db.classes.iter().find(|c| c.name == class)?;
            match c.subclasses.iter().find(|s| s.name == sub) {
                Some(s) => card(&s.name, "", format!("{class} subclass"), PLAIN),
                None => card(&c.name, "", "Class".into(), PLAIN),
            }
        }
        "Feats" => card(&db.feats.iter().find(|f| f.name == id)?.name, "", "Feat".into(), PLAIN),
        "Builds" => card(&format!("{} build", BUILDS.iter().find(|b| b.who == id)?.who), "", "Build".into(), PLAIN),
        "Essentials" => card(&(0..essentials::pages()).map(|n| essentials::page(n).0).find(|n| n == id)?, "", "Essentials".into(), PLAIN),
        "Quests" => {
            let q = db.quests.as_ref()?;
            let x = &q.quests[q.quest(id)?];
            card(&x.title, "", join("Quest", x.act), PLAIN)
        }
        "Talks" => {
            let t = db.quests.as_ref()?.talks.iter().find(|t| t.id == id)?;
            card(&t.title, "", join("Conversation", t.act), PLAIN)
        }
        "People" => {
            let q = db.quests.as_ref()?;
            let p = &q.people[q.person(id)?];
            card(&p.name, "", join("Person", if p.companion { "Companion" } else { p.act }), PLAIN)
        }
        "Missable" => {
            let (act, area) = id.split_once('/')?;
            card(if area.is_empty() { "Elsewhere" } else { area }, "", join("Easy to miss", act), PLAIN)
        }
        "Puzzles" => {
            let p = PUZZLES.iter().find(|p| p.name == id)?;
            card(p.name, "", join("Puzzle", p.act), PLAIN)
        }
        "Maps" => {
            let (act, name) = id.split_once('/')?;
            db.places.as_ref()?.maps.iter().find(|m| m.act == act && m.name == name)?;
            card(name, "", join("Map", act), PLAIN)
        }
        "Spots" => {
            // a named place on a map
            let p = db.places.as_ref()?;
            let (m, w) = p.maps.iter().find_map(|m| m.waypoints.iter().find(|w| w.0 == id).map(|w| (m, w)))?;
            card(&w.0, "", join("Waypoint", m.act), PLAIN)
        }
        "Traders" => {
            let p = db.places.as_ref()?;
            let t = p.traders.iter().map(|t| &p.places[*t as usize]).find(|t| t.who == id)?;
            card(&t.who, "", join("Trader", t.act), PLAIN)
        }
        _ => None,
    }
}

/// Something the search over everything found.
pub struct Hit {
    pub key: String,
    /// the text that fits, when it isn't the name: cut to fit, and in full
    pub note: String,
    pub line: String,
}

/// Scores from here on are for matches in the text.
pub const TEXT: u32 = 20;

/// Lower is better: names, then texts. A guess at a name's typo comes after the
/// same words found as they're written.
pub fn rank(name: Option<u32>, text: Option<u32>) -> Option<u32> {
    match (name, text.map(|t| TEXT + t)) {
        (Some(n), _) if n < 5 => Some(n),
        (Some(_), None) => Some(TEXT + 4),
        (Some(_), Some(t)) => Some(t.min(TEXT + 4)),
        (None, t) => t,
    }
}

/// Everything that fits, best first. `texts` are searched by what's in them.
pub fn find(db: &Db, r: &Rules, query: &str, texts: &[(Tab, View, Arc<Index>)], spoilers: bool) -> Vec<Hit> {
    if query.trim().is_empty() {
        return vec![];
    }
    // (how well it fits, what people look for most, name length)
    let mut v: Vec<((u32, u8, usize), String, Hit)> = vec![];
    let mut add = |name: &str, order: u8, key: &dyn Fn() -> String| {
        if let Some(s) = search::score(query, name, "") {
            // a guess at a name comes after the same words found in a text
            let s = if s < 5 { s } else { TEXT + 4 };
            v.push(((s, order, name.len()), name.to_string(), Hit { key: key(), note: String::new(), line: String::new() }));
        }
    };
    for i in r.items.iter().filter(|i| !i.spare) {
        // gear before pots, pans and fireplaces
        let junk = kind_of(i) == Kind::Other && i.rarity == Rarity::Common;
        add(&i.name, if junk { 3 } else { 0 }, &|| format!("Items/{}", i.id));
    }
    for s in &r.spells {
        // enemy and item actions come after what players can learn
        add(&s.name, if s.classes.is_empty() { 7 } else { 1 }, &|| format!("Spells/{}", s.id));
    }
    for c in &db.classes {
        add(&c.name, 0, &|| format!("Classes/{}", c.name));
        for s in &c.subclasses {
            add(&s.name, 1, &|| format!("Classes/{}/{}", c.name, s.name));
        }
    }
    for f in &db.feats {
        add(&f.name, 2, &|| format!("Feats/{}", f.name));
    }
    for b in BUILDS.iter() {
        add(b.who, 1, &|| format!("Builds/{}", b.who));
    }
    for n in 0..essentials::pages() {
        let name = essentials::page(n).0;
        add(&name, 2, &|| format!("Essentials/{name}"));
    }
    if let Some(q) = &db.quests {
        for x in q.quests.iter().filter(|x| !x.title.is_empty() && !x.id.starts_with("HIDDEN") && !x.steps.is_empty()) {
            add(&x.title, 1, &|| format!("Quests/{}", x.id));
        }
        for p in PUZZLES {
            add(p.name, 2, &|| format!("Puzzles/{}", p.name));
        }
        for p in &q.people {
            add(&p.name, 0, &|| format!("People/{}", p.name));
        }
        for t in &q.talks {
            add(&t.title, 5, &|| format!("Talks/{}", t.id));
        }
    }
    if let Some(p) = &db.places {
        for m in &p.maps {
            add(&m.name, 3, &|| format!("Maps/{}/{}", m.act, m.name));
            for w in &m.waypoints {
                add(&w.0, 4, &|| format!("Spots/{}", w.0));
            }
        }
        for t in p.traders.iter().map(|t| &p.places[*t as usize]) {
            add(&t.who, 2, &|| format!("Traders/{}", t.who));
        }
    }
    for c in r.creatures.iter().filter(|c| !c.unnamed && db.quests.as_ref().is_none_or(|q| q.person(&c.name).is_none())) {
        add(&c.name, 6, &|| format!("Creatures/{}/{}", c.id, c.name));
    }
    // guesses at typos only when no name fits properly
    if v.iter().any(|x| x.0.0 < 5) {
        v.retain(|x| x.0.0 < 5);
    }
    for (order, (tab, view, index)) in texts.iter().enumerate() {
        let known: std::collections::HashSet<String> = v.iter().map(|x| x.2.key.clone()).collect();
        let fits = index.find(query).into_iter().filter_map(|h| Some((key_of(db, r, *tab, *view, h.doc)?, h))).filter(|x| !known.contains(&x.0));
        // so one kind doesn't bury the others
        for (key, h) in fits.take(15) {
            let hide = *tab == Tab::Quests && *view == View::Quests && !spoilers;
            let note = if hide { "found in its journal entries".into() } else { index.excerpt(&h) };
            let line = index.line(&h).to_string();
            v.push(((TEXT + h.cost, order as u8, 0), note.clone(), Hit { key, note, line }));
        }
    }
    v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    // the same thing shows up many times: guards, copies of a spell, one conversation per mood
    let mut had = std::collections::HashSet::new();
    v.into_iter()
        .filter(|(s, name, h)| s.0 >= TEXT || had.insert((h.key.split('/').next().unwrap_or_default().to_string(), name.clone())))
        .map(|x| x.2)
        .take(60)
        .collect()
}

/// The key of a row of a tab's list. None for ones the lists leave out.
fn key_of(db: &Db, r: &Rules, tab: Tab, view: View, n: usize) -> Option<String> {
    Some(match (tab, view) {
        (Tab::Items, _) => format!("Items/{}", r.items.get(n).filter(|i| !i.spare)?.id),
        (Tab::Spells, _) => format!("Spells/{}", r.spells.get(n).filter(|s| !s.classes.is_empty())?.id),
        (Tab::Feats, _) => format!("Feats/{}", db.feats.get(n)?.name),
        (Tab::Maps, _) => db.places.as_ref()?.maps.get(n).map(|m| format!("Maps/{}/{}", m.act, m.name))?,
        (Tab::Quests, View::Quests) => format!("Quests/{}", db.quests.as_ref()?.quests.get(n).filter(|x| !x.title.is_empty() && !x.id.starts_with("HIDDEN") && !x.steps.is_empty())?.id),
        (Tab::Quests, View::Talks) => format!("Talks/{}", db.quests.as_ref()?.talks.get(n)?.id),
        (Tab::Quests, View::People) => format!("People/{}", db.quests.as_ref()?.people.get(n)?.name),
        (Tab::Quests, View::Puzzles) => format!("Puzzles/{}", PUZZLES.get(n)?.name),
        (Tab::Quests, View::Missable) => db.quests.as_ref()?.areas().get(n).map(|a| format!("Missable/{}/{}", a.0, a.1))?,
        _ => return None,
    })
}

impl App {
    /// The open page, if there is one.
    pub fn here(&self, db: &Db) -> Option<String> {
        let o = &self.open;
        Some(match self.f.tab {
            Tab::Home | Tab::Compare => return None,
            Tab::Items => format!("Items/{}", o.item.as_ref()?),
            Tab::Spells => format!("Spells/{}", o.spell.as_ref()?),
            Tab::Creatures => o.creature.as_ref().map(|c| format!("Creatures/{}/{}", c.0, c.1))?,
            Tab::Classes => {
                let c = db.classes.get(o.class)?;
                match o.subclass.and_then(|s| c.subclasses.get(s)) {
                    Some(s) => format!("Classes/{}/{}", c.name, s.name),
                    None => format!("Classes/{}", c.name),
                }
            }
            Tab::Feats => format!("Feats/{}", db.feats.get(o.feat)?.name),
            Tab::Builds => format!("Builds/{}", BUILDS.get(o.build)?.who),
            Tab::Essentials => format!("Essentials/{}", essentials::page(o.essentials.min(essentials::pages() - 1)).0),
            Tab::Maps => db.places.as_ref()?.maps.get(o.map).map(|m| format!("Maps/{}/{}", m.act, m.name))?,
            Tab::Quests => {
                let q = db.quests.as_ref()?;
                match o.view {
                    View::Quests => format!("Quests/{}", o.quest.as_ref()?),
                    View::Talks => format!("Talks/{}", q.talks.get(o.talk)?.id),
                    View::People => format!("People/{}", o.person.as_ref()?),
                    View::Puzzles => format!("Puzzles/{}", PUZZLES.get(o.puzzle)?.name),
                    View::Missable => q.areas().get(o.area).map(|a| format!("Missable/{}/{}", a.0, a.1))?,
                }
            }
        })
    }

    pub fn go(&mut self, db: &Db, key: &str) {
        let Some((tab, id)) = key.split_once('/') else { return };
        match tab {
            "Items" => self.visit(Tab::Items, |o| o.item = Some(id.into())),
            "Spells" => self.visit(Tab::Spells, |o| o.spell = Some(id.into())),
            "Creatures" => self.visit(Tab::Creatures, |o| o.creature = id.split_once('/').map(|(a, b)| (a.into(), b.into()))),
            "Classes" => {
                let (class, sub) = id.split_once('/').unwrap_or((id, ""));
                let Some(n) = db.classes.iter().position(|c| c.name == class) else { return };
                let sub = db.classes[n].subclasses.iter().position(|s| s.name == sub);
                self.visit(Tab::Classes, |o| (o.class, o.subclass) = (n, sub));
            }
            "Feats" => {
                let Some(n) = db.feats.iter().position(|f| f.name == id) else { return };
                self.visit(Tab::Feats, |o| o.feat = n);
            }
            "Builds" => {
                let Some(n) = BUILDS.iter().position(|b| b.who == id) else { return };
                self.visit(Tab::Builds, |o| o.build = n);
            }
            "Essentials" => {
                let Some(n) = (0..essentials::pages()).find(|n| essentials::page(*n).0 == id) else { return };
                self.visit(Tab::Essentials, |o| o.essentials = n);
            }
            "Quests" => self.visit(Tab::Quests, |o| (o.view, o.quest) = (View::Quests, Some(id.into()))),
            "People" => self.visit(Tab::Quests, |o| (o.view, o.person) = (View::People, Some(id.into()))),
            "Talks" => {
                let Some(n) = db.quests.as_ref().and_then(|q| q.talks.iter().position(|t| t.id == id)) else { return };
                self.visit(Tab::Quests, |o| (o.view, o.talk) = (View::Talks, n));
            }
            "Puzzles" => {
                let Some(n) = PUZZLES.iter().position(|p| p.name == id) else { return };
                self.visit(Tab::Quests, |o| (o.view, o.puzzle) = (View::Puzzles, n));
            }
            "Missable" => {
                let Some(n) = db.quests.as_ref().and_then(|q| q.areas().iter().position(|a| format!("{}/{}", a.0, a.1) == id)) else { return };
                self.visit(Tab::Quests, |o| (o.view, o.area) = (View::Missable, n));
            }
            "Maps" => {
                let Some(n) = db.places.as_ref().and_then(|p| p.maps.iter().position(|m| format!("{}/{}", m.act, m.name) == id)) else { return };
                self.visit(Tab::Maps, |o| (o.map, o.spot) = (n, None));
            }
            "Spots" => {
                let Some(p) = &db.places else { return };
                let at = p.maps.iter().enumerate().find_map(|(n, m)| m.waypoints.iter().find(|w| w.0 == id).map(|w| (n, w.1)));
                let Some((n, at)) = at else { return };
                self.visit(Tab::Maps, |o| (o.map, o.spot) = (n, Some((at[0] as i32, at[1] as i32))));
            }
            "Traders" => {
                let Some(p) = &db.places else { return };
                let Some(t) = p.traders.iter().map(|t| &p.places[*t as usize]).find(|t| t.who == id) else { return };
                match t.map.zip(t.at) {
                    Some((m, at)) => self.visit(Tab::Maps, |o| (o.map, o.spot) = (m as usize, Some(at))),
                    None => self.stock(id),
                }
            }
            _ => {}
        }
    }

    /// Items a trader sells.
    pub fn stock(&mut self, who: &str) {
        self.visit(Tab::Items, |o| o.item = None);
        self.f.query = who.into();
        self.clear_filters();
        self.f.kind = Kind::All;
    }

    /// Notes the open page as recently seen.
    // remembers where you've been. doesn't judge. (it judges)
    pub fn remember(&mut self, db: &Db) {
        let here = self.here(db);
        if here == self.last {
            return;
        }
        // the first page of a tab opens by itself, so only count it once it was picked
        let first = matches!(self.f.tab, Tab::Classes | Tab::Feats | Tab::Builds | Tab::Essentials | Tab::Maps) && self.last.as_ref().and_then(|l| l.split('/').next()) != here.as_ref().and_then(|l| l.split('/').next()) && !self.linked;
        self.linked = false;
        self.last = here.clone();
        // going down a list only leaves the page it stopped at
        if self.stepped == (true, true) && !self.recent.is_empty() {
            self.recent.remove(0);
        }
        self.stepped = (false, self.stepped.0);
        if let Some(k) = here.filter(|_| !first) {
            self.recent.retain(|x| *x != k);
            self.recent.insert(0, k);
            self.recent.truncate(RECENT);
        }
    }

    fn texts(&mut self, db: &Db) -> Vec<(Tab, View, Arc<Index>)> {
        let r = db.rules(self.f.honour);
        [(Tab::Quests, View::Quests), (Tab::Quests, View::Puzzles), (Tab::Quests, View::People), (Tab::Quests, View::Missable), (Tab::Items, View::Quests), (Tab::Spells, View::Quests), (Tab::Feats, View::Quests), (Tab::Maps, View::Quests), (Tab::Quests, View::Talks)]
            .into_iter()
            .filter_map(|(t, v)| Some((t, v, self.index(db, r, t, v)?)))
            .collect()
    }

    /// The box at the top that looks through everything.
    pub fn search_box(&mut self, ui: &mut Ui, db: &Db, width: f32) {
        let id = egui::Id::unique("find everything");
        let focused = ui.memory(|m| m.has_focus(id));
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F) || i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.focus_search = true;
        }
        let (mut step, mut enter) = (0i32, false);
        if focused {
            ui.input_mut(|i| {
                step = i.consume_key(Modifiers::NONE, Key::ArrowDown) as i32 - i.consume_key(Modifiers::NONE, Key::ArrowUp) as i32;
                enter = i.consume_key(Modifiers::NONE, Key::Enter);
            });
        }
        let edit = ui.add(egui::TextEdit::singleline(&mut self.query).id(id).hint_text("Search everything  (Ctrl+F)").desired_width(width).margin(vec2(8.0, 5.0)));
        if std::mem::take(&mut self.focus_search) {
            edit.request_focus();
            if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), id) {
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(self.query.chars().count()));
                s.cursor.set_char_range(Some(all));
                s.store(ui.ctx(), id);
            }
        }
        let asked = (self.query.clone(), self.f.honour, self.f.places, self.f.quests);
        if self.hits.0 != asked {
            let texts = self.texts(db);
            self.hits = (asked, find(db, db.rules(self.f.honour), &self.query, &texts, self.spoilers));
            self.hit = 0;
        }
        // a click on a result takes the focus away before it counts
        let over = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| self.hits_rect.contains(p));
        self.hits_open = focused || edit.has_focus() || (self.hits_open && over);
        if !self.hits_open || self.query.trim().is_empty() {
            return;
        }
        let n = self.hits.1.len();
        if step != 0 && n > 0 {
            self.hit = (self.hit as i32 + step).rem_euclid(n as i32) as usize;
        }
        let mut pick = enter.then_some(self.hit);
        let r = db.rules(self.f.honour);
        let shown = egui::Area::new(egui::Id::unique("hits")).order(egui::Order::Foreground).fixed_pos(edit.rect.left_bottom() + vec2(0.0, 4.0)).constrain(true).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(width.max(380.0));
                if n == 0 {
                    ui.label(RichText::new(if self.finding.is_some() { "Nothing yet. Still reading the game files" } else { "Nothing found" }).color(DIM));
                }
                egui::ScrollArea::vertical().max_height(430.0).min_scrolled_height(430.0).show(ui, |ui| {
                    for (i, h) in self.hits.1.iter().enumerate() {
                        let Some(c) = describe(db, r, &h.key) else { continue };
                        let hit = self.card_row(ui, db, &c, &h.note, i == self.hit);
                        if i == self.hit && step != 0 {
                            hit.scroll_to_me(None);
                        }
                        if hit.clicked() {
                            pick = Some(i);
                        }
                    }
                });
            });
        });
        self.hits_rect = shown.response.rect;
        if let Some(h) = pick.filter(|i| *i < n).map(|i| self.hits.1.swap_remove(i)) {
            self.hits = Default::default();
            self.query.clear();
            self.hits_open = false;
            ui.memory_mut(|m| m.surrender_focus(id));
            self.go(db, &h.key);
            // found by its name: then the name is what lights up
            let title = || db.quests.as_ref().and_then(|q| Some(q.quests[q.quest(h.key.strip_prefix("Quests/")?)?].title.clone())).unwrap_or_default();
            self.seek = Some((if h.line.is_empty() { title() } else { h.line }, false)).filter(|s| !s.0.is_empty());
        }
    }

    fn card_row(&self, ui: &mut Ui, db: &Db, c: &Card, found: &str, on: bool) -> egui::Response {
        let (rect, hit) = ui.allocate_exact_size(vec2(ui.available_width(), if found.is_empty() { 28.0 } else { 40.0 }), egui::Sense::click());
        if on || hit.hovered() {
            let v = ui.visuals();
            ui.painter().rect_filled(rect, 4.0, if on { v.selection.bg_fill } else { v.widgets.hovered.weak_bg_fill });
        }
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(6.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        self.icon(&mut ui, db, &c.icon, 22.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(&c.note).small().color(DIM)).selectable(false));
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let name = egui::Label::new(RichText::new(&c.name).color(c.color)).truncate().selectable(false);
                if found.is_empty() {
                    ui.add(name);
                    return;
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(3.0);
                    ui.add(name);
                    ui.add(egui::Label::new(RichText::new(found).size(11.5).color(DIM)).truncate().selectable(false));
                });
            });
        });
        hit.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// Pinned or recent pages. Ones that can't be looked up yet are left out.
    fn cards(&mut self, ui: &mut Ui, db: &Db, keys: &[String]) {
        let r = db.rules(self.f.honour);
        let mut pick = None;
        for k in keys {
            if let Some(c) = describe(db, r, k)
                && self.card_row(ui, db, &c, "", false).clicked()
            {
                pick = Some(k.clone());
            }
        }
        if let Some(k) = pick {
            self.go(db, &k);
        }
    }

    pub fn home_page(&mut self, ui: &mut Ui, db: &Db) {
        ui.add_space(10.0);
        ui.label(RichText::new("Where are you in the game?").size(20.0).strong());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for act in essentials::SHOPS {
                let on = self.act == act;
                if ui.add(egui::Button::selectable(on, RichText::new(act).size(16.0)).min_size(vec2(90.0, 32.0))).clicked() {
                    self.act = act;
                }
            }
        });
        ui.add_space(8.0);
        let act = self.act;
        let shop = essentials::GROUPS.len() + essentials::SHOPS.iter().position(|a| *a == act).unwrap_or(0);
        ui.columns(2, |c| {
            if big(&mut c[0], "Quests", &format!("What to do in {}, and how each one can end", act.to_lowercase())) {
                self.visit(Tab::Quests, |o| (o.view, o.quest) = (View::Quests, None));
                self.f.query.clear();
                self.f.act = act.into();
            }
            if big(&mut c[1], "Easy to miss", "Things on a timer, and what the journal never tells you") {
                let first = db.quests.as_ref().and_then(|q| q.areas().iter().position(|a| a.0 == act)).unwrap_or(0);
                self.visit(Tab::Quests, |o| (o.view, o.area) = (View::Missable, first));
                self.f.query.clear();
                self.f.act = act.into();
            }
            if big(&mut c[0], "Maps", "Waypoints, traders, quests and magic items") {
                let best = db.places.as_ref().and_then(|p| main_map(p, act));
                self.visit(Tab::Maps, |o| (o.map, o.spot) = (best.unwrap_or(o.map), None));
                self.f.query.clear();
                self.f.act = act.into();
            }
            if big(&mut c[1], "Shopping list", "Who sells the potions, scrolls and arrows you want") {
                self.visit(Tab::Essentials, |o| o.essentials = shop);
                self.f.query.clear();
            }
        });
        ui.add_space(18.0);
        ui.columns(2, |c| {
            let (pins, recent) = (self.pins.clone(), self.recent.clone());
            c[0].label(RichText::new("Pinned").strong().size(15.0).color(GOLD));
            if pins.is_empty() {
                c[0].label(RichText::new("Press Pin on a page to keep it here").color(DIM));
            }
            self.cards(&mut c[0], db, &pins);
            c[1].label(RichText::new("Last opened").strong().size(15.0).color(GOLD));
            if recent.is_empty() {
                c[1].label(RichText::new("Pages you open show up here").color(DIM));
            }
            self.cards(&mut c[1], db, &recent);
        });
        ui.add_space(14.0);
        ui.label(RichText::new("Ctrl+F searches everything. Up and down go through a list, Alt+Left goes back, Ctrl and + or - change the text size.").color(DIM));
    }

    /// For a tab with nothing open.
    pub fn nothing(&mut self, ui: &mut Ui, db: &Db, what: &str) {
        ui.add_space(40.0);
        ui.label(RichText::new(format!("Pick {what} from the list")).size(18.0));
        ui.label(RichText::new("or press the down key to go through them").color(DIM));
        let tab = format!("{:?}/", self.f.tab);
        let recent: Vec<String> = self.recent.iter().filter(|k| k.starts_with(&tab)).take(6).cloned().collect();
        if !recent.is_empty() {
            ui.add_space(16.0);
            ui.label(RichText::new("Last opened").strong().size(15.0).color(GOLD));
            ui.scope(|ui| {
                ui.set_max_width(420.0);
                self.cards(ui, db, &recent);
            });
        }
    }
}

/// The map of an act with the most waypoints.
pub fn main_map(p: &Places, act: &str) -> Option<usize> {
    (0..p.maps.len()).filter(|n| p.maps[*n].act == act).max_by_key(|n| p.maps[*n].waypoints.len())
}

/// A wide button with a line of explanation.
// button, but large. science has gone too far
fn big(ui: &mut Ui, name: &str, about: &str) -> bool {
    let (rect, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), egui::Sense::click());
    let w = ui.style().interact(&hit);
    ui.painter().rect(rect, 6.0, w.weak_bg_fill, egui::Stroke::new(1.0, if hit.hovered() { GOLD } else { Color32::from_gray(60) }), egui::StrokeKind::Inside);
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 8.0))));
    ui.add(egui::Label::new(RichText::new(name).size(16.0).strong().color(GOLD)).selectable(false));
    ui.add(egui::Label::new(RichText::new(about).size(12.5).color(DIM)).truncate().selectable(false));
    hit.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the game: BG3_PATH=... cargo test
    #[test]
    fn finds_across_tabs() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let db = Db::load(std::path::Path::new(&path)).unwrap();
        let r = db.rules(false);
        let first = |q: &str| find(&db, r, q, &[], false).first().and_then(|h| describe(&db, r, &h.key)).map(|c| c.name).unwrap_or_default();
        assert_eq!(first("fireball"), "Fireball");
        assert_eq!(first("firebal"), "Fireball");
        assert_eq!(first("giantslayer"), "Balduran's Giantslayer");
        assert_eq!(first("battle master"), "Battle Master");
        assert_eq!(first("great weapon master"), "Great Weapon Master");
        assert!(find(&db, r, " ", &[], false).is_empty());
        // every result can be shown, and none is listed twice
        let all = find(&db, r, "a", &[], false);
        assert!(all.len() > 20 && all.iter().all(|h| describe(&db, r, &h.key).is_some()));
    }

    /// A line of dialogue by a sloppy quote, from the search over everything.
    #[test]
    fn finds_lines() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let path = std::path::Path::new(&path);
        let mut db = Db::load(path).unwrap();
        let ids = db.normal.items.iter().map(|i| i.id.clone()).collect();
        let (_, rest) = crate::places::load(path, &db.common, &db.normal).unwrap();
        let mut q = crate::quests::load(&rest.paks, &db.common, &ids, &rest.tables, &rest.names);
        q.make_index();
        let texts = [(Tab::Quests, View::Quests, q.index[0].clone()), (Tab::Quests, View::Missable, q.index[2].clone()), (Tab::Quests, View::Talks, q.index[1].clone())];
        db.quests = Some(q);
        for (typed, line) in [("frendly face you havent the looks", "friendly face"), ("trust me i wont fail you", "Trust me. I won't fail you"), ("not a chanse hes ours", "Not a chance! He's ours!")] {
            let t = std::time::Instant::now();
            let all = find(&db, &db.normal, typed, &texts, false);
            println!("{typed}: {} in {:?}", all.len(), t.elapsed());
            assert!(all.iter().take(5).any(|h| h.line.contains(line)), "{typed}: {:?}", all.iter().take(5).map(|h| &h.line).collect::<Vec<_>>());
        }
        // endings stay hidden unless spoilers are on. The line is only kept to light it up
        let hidden = find(&db, &db.normal, "barcus windmill", &texts, false);
        assert!(hidden.iter().filter(|h| h.key.starts_with("Quests/")).all(|h| h.note == "found in its journal entries"));
    }
}
