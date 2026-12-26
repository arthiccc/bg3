//! The list on the left and the page on the right, for every tab.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use eframe::egui::{self, Color32, RichText, Ui, vec2};

use crate::builds::{BUILDS, Build};
use crate::calc::{self, Edge};
use crate::db::{Class, Creature, Db, Item, Level, Rarity, Rules, Spell};
use crate::flow::Flow;
use crate::minmax::{self, Damage, Split, Style};
use crate::places::{Find, How, Lock, Place, Places, Seller};
use crate::puzzles::{self, PUZZLES};
use crate::quests::{self, ACTS, Outcome, Quests, region};
use crate::{App, DIM, GOLD, GOOD, Kind, Sort, Tab, View, advice, essentials, fuzzy, home, search, text};

/// The min-max tables of the open build. Kept, since they go through every weapon.
pub struct Ranks {
    pub build: usize,
    pub ac: i32,
    /// per act: (item id, damage at level 12)
    weapons: Vec<Vec<(String, Damage)>>,
    /// (level, weapon, damage) along the way
    levels: Vec<(u32, String, Damage)>,
    splits: Vec<(Split, Damage)>,
    /// the most damage with nothing that has to stay
    free: Option<(Split, Damage)>,
    /// (item id, what it adds to a turn, whether the plan has it)
    gear: Vec<(String, f64, bool)>,
    /// the plan's own place among the splits
    place: usize,
    spells: Vec<(String, u32, f64)>,
}

pub fn rank(db: &Db, p: Option<&Places>, n: usize, ac: i32) -> Ranks {
    let b = &BUILDS[n];
    let end = b.split(12);
    let mut out = Ranks { build: n, ac, weapons: vec![], levels: vec![], splits: vec![], free: None, gear: vec![], place: 0, spells: vec![] };
    let Some(style) = b.style else {
        let Some((class, sub, _)) = b.steps.iter().max_by_key(|s| s.2) else { return out };
        out.spells = minmax::spells(db, class, sub, 6).into_iter().take(10).map(|(s, slot, d)| (s.id.clone(), slot, d)).collect();
        return out;
    };
    let mut best = None;
    for (act, level) in [(1, 5), (2, 8), (3, 12)] {
        let mut item = None;
        if let Some(p) = p.filter(|_| style != Style::Blast) {
            let all = minmax::weapons(db, p, &end, style, b.who, b.score_at(12), ac, act, &b.bonus(db, act));
            item = all.first().map(|x| x.0);
            out.weapons.push(all.into_iter().take(6).map(|(i, d)| (i.id.clone(), d)).collect());
        }
        let fx = item.map_or(b.bonus(db, act), |i| b.bonus(db, act) + minmax::effects(db, i, style, b.who));
        if let Some(d) = minmax::damage(&b.split(level), style, item, b.score_at(level), ac, &fx) {
            out.levels.push((level, item.map(|i| i.id.clone()).unwrap_or_default(), d));
        }
        best = item;
    }
    let own = best.map(|i| minmax::effects(db, i, style, b.who)).unwrap_or_default();
    let fx = b.bonus(db, 3) + own;
    if let Some(p) = p.filter(|_| !b.balanced()) {
        let on = b.wear(db, 3);
        let all = minmax::gear(db, p, &end, style, b.who, best, b.score_at(12), ac, 3, &own);
        // a few for each spot, or it's a list of gloves
        let mut had: HashMap<&str, usize> = HashMap::new();
        let few = all.into_iter().filter(|(i, _)| {
            let n = had.entry(minmax::slot(i).map_or("", |s| s.0)).or_default();
            *n += 1;
            *n <= 4
        });
        out.gear = few.take(16).map(|(i, d)| (i.id.clone(), d, on.iter().any(|o| o.name == i.name))).collect();
    }
    // a balanced split isn't there to win that
    if b.balanced() {
        return out;
    }
    let all = minmax::splits(b.against, b.keep, style, best, b.score_at(12), ac, &fx);
    out.free = minmax::splits(b.against, ("Fighter", 0), style, best, b.score_at(12), ac, &fx).into_iter().next().filter(|f| all.first().is_some_and(|a| f.1.fight() > a.1.fight() * 1.001));
    out.place = all.iter().position(|x| x.0 == end).unwrap_or(0);
    out.splits = all.into_iter().enumerate().filter(|(i, x)| *i < 5 || x.0 == end).map(|x| x.1).collect();
    out
}

const ICON: f32 = 28.0;
/// Behind a line that was searched for.
const FOUND: Color32 = Color32::from_rgb(110, 80, 30);
pub const ABILITIES: [&str; 6] = ["STR", "DEX", "CON", "INT", "WIS", "CHA"];

// legendary is orange because the dragons voted
pub fn rarity_color(r: Rarity) -> Color32 {
    match r {
        Rarity::Common => Color32::from_gray(215),
        Rarity::Uncommon => Color32::from_rgb(70, 200, 90),
        Rarity::Rare => Color32::from_rgb(90, 170, 255),
        Rarity::VeryRare => Color32::from_rgb(235, 90, 190),
        Rarity::Legendary => Color32::from_rgb(235, 170, 50),
    }
}

/// Average damage per hit with one hand, before any character's bonuses.
fn average(i: &Item) -> f64 {
    let Some(w) = &i.weapon else { return i.base_ac as f64 };
    let extra: f64 = w.extra.iter().filter_map(|e| text::average(&e.0)).sum();
    text::average(&w.damage).unwrap_or(0.0) + w.enchantment as f64 + extra
}

// LOUD TEXT
pub fn heading(ui: &mut Ui, s: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(s).strong().size(15.0).color(GOLD));
}

fn row(ui: &mut Ui, name: &str, value: &str) {
    if !value.is_empty() {
        ui.label(RichText::new(name).color(DIM));
        // a grid cell doesn't wrap by itself
        if value.len() > 34 {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().clamp(140.0, 600.0));
                ui.label(value);
            });
        } else {
            ui.label(value);
        }
        ui.end_row();
    }
}

fn level_name(l: u32) -> String {
    if l == 0 { "Cantrip".into() } else { format!("Level {l}") }
}

// (score - 10) / 2, rounded down, the way the Dark Powers round your hopes
pub fn modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

/// Play or stop, drawn here since fonts differ in which symbols they have.
fn sound_button(ui: &mut Ui, playing: bool, text: &str) -> egui::Response {
    let text = ui.painter().layout_no_wrap(text.into(), egui::FontId::proportional(13.0), Color32::from_gray(225));
    let wide = if text.size().x > 0.0 { 26.0 + text.size().x + 9.0 } else { 26.0 };
    let (rect, hit) = ui.allocate_exact_size(vec2(wide, 20.0), egui::Sense::click());
    let edge = if playing || hit.hovered() { GOLD } else { Color32::from_rgb(120, 92, 48) };
    let p = ui.painter();
    p.rect(rect, 10.0, if hit.hovered() { Color32::from_rgb(70, 52, 30) } else { Color32::from_rgb(44, 36, 28) }, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let c = rect.left_center() + vec2(13.0, 0.0);
    if playing {
        p.rect_filled(egui::Rect::from_center_size(c, vec2(8.0, 8.0)), 1.0, GOLD);
    } else {
        p.add(egui::Shape::convex_polygon(vec![c + vec2(-3.0, -5.0), c + vec2(5.0, 0.0), c + vec2(-3.0, 5.0)], GOLD, egui::Stroke::NONE));
    }
    p.galley(egui::pos2(rect.left() + 24.0, rect.center().y - text.size().y / 2.0), text, Color32::WHITE);
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl App {
    pub fn icon(&self, ui: &mut Ui, db: &Db, key: &str, size: f32) {
        match db.icons.get(key).and_then(|i| Some((self.sheets.get(i.sheet)?, i.uv))) {
            Some((t, [u1, v1, u2, v2])) => {
                let uv = egui::Rect::from_min_max(egui::pos2(u1, v1), egui::pos2(u2, v2));
                ui.add(egui::Image::new((t.id(), vec2(size, size))).uv(uv));
            }
            None => {
                ui.allocate_space(vec2(size, size));
            }
        }
    }

    pub fn pages(&mut self, ui: &mut Ui, db: &Db) {
        let r = db.rules(self.f.honour);
        self.f.view = self.open.view;
        if !matches!(self.f.tab, Tab::Compare | Tab::Home) {
            egui::Panel::left("list").default_size(330.0).size_range(260.0..=460.0).show(ui, |ui| self.list(ui, db, r));
        }
        if self.f.tab == Tab::Maps {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.map_page(ui, db));
            return;
        }
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both().id_salt((self.f.tab as u8, self.here(db))).auto_shrink(false).show(ui, |ui| {
                // the pages make their own columns, see flow.rs
                if self.f.tab == Tab::Home {
                    ui.set_max_width(ui.available_width().min(1200.0));
                }
                // a quest has it next to its other buttons
                if self.f.tab != Tab::Quests || !matches!(self.f.view, View::Quests | View::People) {
                    self.pin_corner(ui, db);
                }
                match self.f.tab {
                    Tab::Home => self.home_page(ui, db),
                    Tab::Items => self.item_page(ui, db, r),
                    Tab::Spells => self.spell_page(ui, db, r),
                    Tab::Classes => self.class_page(ui, db, r),
                    Tab::Feats => self.feat_page(ui, db, r),
                    Tab::Creatures => self.creature_page(ui, db, r),
                    Tab::Quests => self.quest_tab(ui, db),
                    Tab::Maps => {}
                    Tab::Builds => self.build_page(ui, db, r),
                    Tab::Essentials => self.essentials_page(ui, db),
                    Tab::Compare => self.compare_page(ui, db, r),
                }
                ui.add_space(24.0);
            });
        });
    }

    /// Columns for the open page. Anything that swaps its content out counts as
    /// another page, or the plan ends up being about a page that's dead.
    pub fn flow(&self, ui: &Ui, db: &Db, narrowest: f32, most: usize) -> Flow {
        let state = (db.places.is_some(), db.quests.is_some(), self.spoilers, self.f.honour, self.every_answer);
        Flow::new(ui, (self.f.tab as u8, self.f.view as u8, self.here(db), state), narrowest, most)
    }

    /// In the corner of a page, next to the title.
    fn pin_corner(&mut self, ui: &mut Ui, db: &Db) {
        let at = egui::Rect::from_min_size(egui::pos2(ui.max_rect().left() + ui.available_width() - 84.0, ui.cursor().top() + 8.0), vec2(80.0, 24.0));
        let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::right_to_left(egui::Align::Center)));
        self.pin_button(&mut corner, db);
    }

    /// Keeps the open page on the start page.
    pub fn pin_button(&mut self, ui: &mut Ui, db: &Db) {
        let Some(key) = self.here(db).filter(|k| home::describe(db, db.rules(self.f.honour), k).is_some()) else { return };
        let on = self.pins.contains(&key);
        let b = egui::Button::selectable(on, if on { "Pinned" } else { "Pin" });
        if ui.add(b).on_hover_text(if on { "Take it off the start page" } else { "Keep it on the start page" }).clicked() {
            if on {
                self.pins.retain(|p| *p != key);
            } else {
                self.pins.push(key);
            }
        }
    }

    /// Everything that narrows the list, except the text.
    pub fn clear_filters(&mut self) {
        let f = &mut self.f;
        (f.group, f.rarity, f.act) = (String::new(), None, String::new());
        (f.level, f.class, f.school) = (None, String::new(), String::new());
        (f.concentration, f.ritual, f.who) = (false, false, String::new());
    }

    /// Whether the open tab's list is narrowed down.
    fn filtered(&self) -> bool {
        let f = &self.f;
        let act = !f.act.is_empty();
        !f.query.is_empty()
            || match f.tab {
                Tab::Items => act || !f.group.is_empty() || f.rarity.is_some(),
                Tab::Spells => f.level.is_some() || !f.class.is_empty() || !f.school.is_empty() || f.concentration || f.ritual,
                Tab::Maps => act,
                Tab::Quests => act || (f.view == View::Talks && !f.who.is_empty()),
                _ => false,
            }
    }

    // ------------------------------------------------------------- lists

    fn filters(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.f.query)
                .id(egui::Id::unique("filter"))
                .hint_text(match self.f.tab {
                    Tab::Items => "Filter by name, effect, trader or area",
                    Tab::Maps => "Filter maps, waypoints and places",
                    Tab::Quests => "Search titles and every line, typos are ok",
                    Tab::Spells | Tab::Feats => "Filter by name or effect",
                    _ => "Filter this list",
                })
                .desired_width(f32::INFINITY),
        );
        let combo = |ui: &mut Ui, id: &str, all: &str, value: &mut String, mut options: Vec<String>| {
            options.sort();
            options.dedup();
            egui::ComboBox::from_id_salt(id).selected_text(if value.is_empty() { all.to_string() } else { value.clone() }).show_ui(ui, |ui| {
                ui.selectable_value(value, String::new(), all);
                for o in options {
                    ui.selectable_value(value, o.clone(), o);
                }
            });
        };
        match self.f.tab {
            Tab::Items => {
                ui.horizontal(|ui| {
                    for (k, name) in [(Kind::All, "All"), (Kind::Weapons, "Weapons"), (Kind::Worn, "Armour + jewellery"), (Kind::Other, "Other")] {
                        if ui.selectable_label(self.f.kind == k, name).clicked() {
                            self.f.kind = k;
                            self.f.group.clear();
                        }
                    }
                });
                ui.horizontal(|ui| {
                    let kind = self.f.kind;
                    let groups = r.items.iter().filter(|i| kind == Kind::All || kind_of(i) == kind).map(|i| i.group.clone()).collect();
                    combo(ui, "group", "All types", &mut self.f.group, groups);
                    egui::ComboBox::from_id_salt("sort")
                        .selected_text(match self.f.sort {
                            Sort::Name => "By name",
                            Sort::Rarity => "By rarity",
                            Sort::Power => "By damage / AC",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.f.sort, Sort::Name, "By name");
                            ui.selectable_value(&mut self.f.sort, Sort::Rarity, "By rarity");
                            ui.selectable_value(&mut self.f.sort, Sort::Power, "By damage / AC");
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    for x in Rarity::ALL {
                        let on = self.f.rarity == Some(x);
                        if ui.selectable_label(on, RichText::new(x.label()).color(rarity_color(x))).clicked() {
                            self.f.rarity = (!on).then_some(x);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if db.places.is_some() {
                        let acts = ["Prologue", "Act 1", "Act 2", "Between act 2 and 3", "Act 3", "Finale"].map(String::from).to_vec();
                        combo(ui, "act", "Any act", &mut self.f.act, acts);
                    }
                    ui.checkbox(&mut self.f.spare, "Copies and tests").on_hover_text("Also show copies that look the same, and the developers' test versions");
                });
            }
            Tab::Spells => {
                ui.horizontal(|ui| {
                    for l in 0..=6 {
                        let on = self.f.level == Some(l);
                        if ui.selectable_label(on, if l == 0 { "Cantrip".to_string() } else { l.to_string() }).clicked() {
                            self.f.level = (!on).then_some(l);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    combo(ui, "class", "Any class", &mut self.f.class, db.classes.iter().map(|c| c.name.clone()).collect());
                    let schools = r.spells.iter().filter(|s| !s.school.is_empty()).map(|s| s.school.clone()).collect();
                    combo(ui, "school", "Any school", &mut self.f.school, schools);
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.f.concentration, "Concentration");
                    ui.checkbox(&mut self.f.ritual, "Ritual");
                });
                ui.checkbox(&mut self.f.all_spells, "Also item, enemy and other actions");
            }
            Tab::Maps => {
                let acts = ACTS.iter().filter(|a| !a.is_empty()).map(|a| a.to_string()).collect();
                combo(ui, "map act", "Any act", &mut self.f.act, acts);
            }
            Tab::Quests => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.selectable_value(&mut self.open.view, View::Quests, "Quests");
                    ui.selectable_value(&mut self.open.view, View::Talks, "Conversations");
                    ui.selectable_value(&mut self.open.view, View::People, "People");
                    ui.selectable_value(&mut self.open.view, View::Missable, "Easy to miss");
                    ui.selectable_value(&mut self.open.view, View::Puzzles, "Puzzles");
                });
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("quest act").selected_text(if self.f.act.is_empty() { "Any act" } else { &self.f.act }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.f.act, String::new(), "Any act");
                        for a in ACTS.iter().filter(|a| !a.is_empty()) {
                            ui.selectable_value(&mut self.f.act, a.to_string(), *a);
                        }
                        ui.selectable_value(&mut self.f.act, SEVERAL.into(), SEVERAL);
                    });
                    if self.f.view == View::Talks {
                        let all = ["Astarion", "Gale", "Halsin", "Jaheira", "Karlach", "Lae'zel", "Minsc", "Minthara", "Shadowheart", "Wyll"].map(String::from).to_vec();
                        combo(ui, "who", "Anyone's approval", &mut self.f.who, all);
                    }
                });
                ui.checkbox(&mut self.spoilers, "Show spoilers").on_hover_text("Open the endings without clicking each one");
            }
            Tab::Creatures => {
                ui.checkbox(&mut self.f.unnamed, "Also ones with only an internal name").on_hover_text("Some bosses get their name from the level they're placed in, which this app doesn't read yet");
            }
            _ => {}
        }
    }

    /// The texts of a tab's list, put together the first time they're searched.
    pub fn index(&mut self, db: &Db, r: &Rules, tab: Tab, view: View) -> Option<Arc<fuzzy::Index>> {
        if tab == Tab::Quests {
            return db.quests.as_ref().map(|q| q.index[view as usize].clone());
        }
        if matches!(tab, Tab::Home | Tab::Compare | Tab::Creatures) {
            return None;
        }
        let key = (tab as u8, self.f.honour, db.places.is_some());
        if let Some(x) = self.index.get(&key) {
            return Some(x.clone());
        }
        let mut x = fuzzy::Index::default();
        let effect = |id: &String| db.passive(r, id).map(|p| format!("{}: {}", p.name, p.text));
        match tab {
            Tab::Items => {
                for (n, i) in r.items.iter().enumerate() {
                    x.add(n, &i.name);
                    x.add(n, &i.text);
                    i.uses.iter().for_each(|u| x.add(n, &u.1));
                    i.boosts.iter().cloned().chain(i.passives.iter().filter_map(effect)).for_each(|t| x.add(n, &t));
                    if let Some(p) = &db.places {
                        sources(p, &i.id).lines().collect::<HashSet<_>>().into_iter().for_each(|t| x.add(n, t));
                    }
                }
            }
            Tab::Spells => {
                for (n, s) in r.spells.iter().enumerate() {
                    x.add(n, &s.name);
                    x.add(n, &s.text);
                }
            }
            Tab::Classes => {
                for (n, c) in db.classes.iter().enumerate() {
                    x.add(n, &c.name);
                    c.subclasses.iter().for_each(|s| x.add(n, &s.name));
                }
            }
            Tab::Feats => {
                for (n, f) in db.feats.iter().enumerate() {
                    x.add(n, &f.name);
                    x.add(n, &f.text);
                }
            }
            Tab::Maps => {
                for (n, m) in db.places.iter().flat_map(|p| p.maps.iter().enumerate()) {
                    x.add(n, &m.name);
                    m.waypoints.iter().for_each(|w| x.add(n, &w.0));
                }
                // the smaller places on them too: the Guildhall is on the sewers' map
                let mut had = HashSet::new();
                for (p, a) in db.places.iter().flat_map(|p| p.places.iter().map(move |a| (p, a))) {
                    let Some(n) = a.map.map(|m| m as usize) else { continue };
                    if !a.area.is_empty() && a.area != p.maps[n].name && !a.area.contains(", near ") && had.insert((n, a.area.as_str())) {
                        x.add(n, &a.area);
                    }
                }
            }
            Tab::Builds => {
                for (n, b) in BUILDS.iter().enumerate() {
                    x.add(n, b.who);
                    x.add(n, b.title);
                    b.steps.iter().for_each(|s| x.add(n, &format!("{} {}", s.0, s.1)));
                }
            }
            Tab::Essentials => {
                for n in 0..essentials::pages() {
                    x.add(n, &essentials::page(n).0);
                    essentials::GROUPS.get(n).into_iter().flat_map(|g| g.needs).for_each(|i| x.add(n, i.item));
                }
            }
            _ => {}
        }
        let x = Arc::new(x);
        self.index.insert(key, x.clone());
        Some(x)
    }

    fn make_rows(&mut self, db: &Db, r: &Rules) {
        if self.made.as_ref() == Some(&self.f) {
            return;
        }
        let index = self.index(db, r, self.f.tab, self.f.view);
        let f = &self.f;
        let q = f.query.trim().to_lowercase();
        let hits: HashMap<usize, fuzzy::Hit> = index.as_ref().map(|x| x.find(&q)).unwrap_or_default().into_iter().map(|h| (h.doc, h)).collect();
        // names first, then things with it in their text
        let score = |name: &str, id: &str, n: usize| home::rank(search::score(&f.query, name, id), hits.get(&n).map(|h| h.cost));
        let mut v: Vec<(u32, usize)> = match f.tab {
            Tab::Items => r
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| (f.kind == Kind::All || kind_of(i) == f.kind) && (f.group.is_empty() || i.group == f.group) && f.rarity.is_none_or(|x| x == i.rarity) && (f.spare || !i.spare))
                .filter(|(_, i)| f.act.is_empty() || db.places.as_ref().is_some_and(|p| p.sure(&i.id).any(|x| x.act == f.act)))
                .filter_map(|(n, i)| Some((score(&i.name, &i.id, n)?, n)))
                .collect(),
            Tab::Spells => r
                .spells
                .iter()
                .enumerate()
                .filter(|(_, s)| (f.all_spells || !s.classes.is_empty()) && f.level.is_none_or(|l| l == s.level && !s.school.is_empty()) && (f.class.is_empty() || s.classes.iter().any(|c| c.0 == f.class || c.0.starts_with(&format!("{} (", f.class)))) && (f.school.is_empty() || s.school == f.school) && (!f.concentration || s.concentration) && (!f.ritual || s.ritual))
                .filter_map(|(n, s)| Some((score(&s.name, &s.id, n)?, n)))
                .collect(),
            Tab::Classes => db.classes.iter().enumerate().filter_map(|(n, c)| Some((score(&c.name, "", n)?, n))).collect(),
            Tab::Feats => db.feats.iter().enumerate().filter_map(|(n, x)| Some((score(&x.name, "", n)?, n))).collect(),
            Tab::Creatures => r.creatures.iter().enumerate().filter(|(_, c)| f.unnamed || !c.unnamed).filter_map(|(n, c)| Some((score(&c.name, &c.id, n)?, n))).collect(),
            Tab::Essentials => (0..essentials::pages()).filter_map(|n| Some((score(&essentials::page(n).0, "", n)?, n))).collect(),
            Tab::Builds => BUILDS.iter().enumerate().filter_map(|(n, b)| Some((score(b.who, "", n)?, n))).collect(),
            Tab::Maps => db.places.as_ref().map_or(vec![], |p| {
                let mut v: Vec<(u32, usize)> = p.maps.iter().enumerate().filter(|(_, m)| f.act.is_empty() || f.act == m.act).filter_map(|(n, m)| Some((score(&m.name, "", n)?, n))).collect();
                // the big ones first, camps last
                v.sort_by_key(|x| {
                    let m = &p.maps[x.1];
                    (ACTS.iter().position(|a| *a == m.act), m.name == "Campsite", m.waypoints.is_empty(), -(m.sheet.size[0] * m.sheet.size[1]) as i64)
                });
                v
            }),
            Tab::Quests => db.quests.as_ref().map_or(vec![], |z| {
                let act = |a: &str| f.act.is_empty() || f.act == a || (f.act == SEVERAL && a.is_empty());
                match f.view {
                    View::Quests => {
                        let mut v: Vec<(u32, usize)> = z.quests.iter().enumerate().filter(|(_, x)| !x.title.is_empty() && !x.id.starts_with("HIDDEN") && !x.steps.is_empty() && act(x.act)).filter_map(|(n, x)| Some((score(&x.title, &x.id, n)?, n))).collect();
                        v.sort_by_key(|x| (ACTS.iter().position(|a| *a == z.quests[x.1].act), &z.quests[x.1].title));
                        v
                    }
                    View::Talks => z.talks.iter().enumerate().filter(|(_, t)| act(t.act) && (f.who.is_empty() || t.choices.iter().any(|c| c.good.approval.iter().chain(&c.bad.approval).any(|a| a.0 == f.who)))).filter_map(|(n, t)| Some((score(&t.title, &t.id, n)?, n))).collect(),
                    View::People => {
                        let mut v: Vec<(u32, usize)> = z.people.iter().enumerate().filter(|(_, p)| f.act.is_empty() || p.act == f.act || p.folk.act == f.act).filter_map(|(n, p)| Some((score(&p.name, "", n)?, n))).collect();
                        // who you travel with first, then whoever has the most to say
                        v.sort_by_key(|x| (!z.people[x.1].companion, std::cmp::Reverse(z.people[x.1].lines)));
                        v
                    }
                    View::Puzzles => PUZZLES.iter().enumerate().filter(|(_, p)| act(p.act)).filter_map(|(n, p)| Some((score(p.name, "", n)?, n))).collect(),
                    View::Missable => z.areas().iter().enumerate().filter(|(_, a)| act(a.0)).filter_map(|(n, a)| Some((score(&a.1, "", n)?, n))).collect(),
                }
            }),
            Tab::Compare | Tab::Home => vec![],
        };
        if f.tab == Tab::Items {
            match f.sort {
                Sort::Name => {}
                Sort::Rarity => v.sort_by(|a, b| r.items[b.1].rarity.cmp(&r.items[a.1].rarity)),
                Sort::Power => v.sort_by(|a, b| average(&r.items[b.1]).total_cmp(&average(&r.items[a.1]))),
            }
        }
        if !q.is_empty() {
            v.sort_by_key(|x| x.0);
        }
        self.notes.clear();
        for (s, n) in v.iter().filter(|x| x.0 >= home::TEXT) {
            // endings of quests stay hidden here too
            if let (Some(h), Some(x)) = (hits.get(n), &index) {
                let hide = f.tab == Tab::Quests && f.view == View::Quests && !self.spoilers;
                let _ = s;
                self.notes.insert(*n, (if hide { "found in its journal entries".into() } else { x.excerpt(h) }, x.line(h).to_string()));
            }
        }
        self.rows = v.into_iter().map(|x| x.1).collect();
        self.made = Some(self.f.clone());
    }

    fn list(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        self.filters(ui, db, r);
        // a link can lead to an item the open kind doesn't have
        if self.reveal
            && self.f.tab == Tab::Items
            && self.f.kind != Kind::All
            && let Some(i) = self.open.item.as_ref().and_then(|id| r.item_at.get(id))
        {
            let kind = kind_of(&r.items[*i]);
            if kind != self.f.kind {
                self.f.kind = kind;
                self.f.group.clear();
            }
        }
        let changed = self.made.as_ref() != Some(&self.f);
        self.make_rows(db, r);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} shown", self.rows.len())).color(DIM).small());
            if self.filtered() && ui.link(RichText::new("Clear filters").small()).clicked() {
                self.f.query.clear();
                self.clear_filters();
            }
        });
        ui.separator();
        if self.f.tab == Tab::Quests
            && self.f.view == View::Quests
            && self.f.query.trim().is_empty()
            && !self.rows.is_empty()
            && let Some(q) = &db.quests
        {
            self.quest_log(ui, q);
            return;
        }
        let waiting = self.finding.is_some() && ((self.f.tab == Tab::Quests && db.quests.is_none()) || (self.f.tab == Tab::Maps && db.places.is_none()));
        if self.rows.is_empty() && !waiting {
            ui.add_space(10.0);
            ui.label("Nothing here fits");
            if !self.f.query.trim().is_empty() && ui.button("Search everything instead").clicked() {
                self.query = std::mem::take(&mut self.f.query);
                self.focus_search = true;
            }
        }
        let mut pick = None;
        // up and down, unless something else is using the keys
        let busy = ui.memory(|m| m.focused()).is_some_and(|f| f != egui::Id::unique("filter"));
        let step = if busy || self.rows.is_empty() { 0 } else { ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) as i32 - i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) as i32) };
        // a different list starts at the top
        let mut offset = changed.then_some(0.0);
        if step != 0 || self.reveal {
            let at = self.rows.iter().position(|n| self.is_open(r, db, *n));
            let to = if step == 0 { at } else { Some(at.map_or(0, |a| (a as i32 + step).clamp(0, self.rows.len() as i32 - 1) as usize)) };
            if let Some(to) = to {
                if step != 0 {
                    pick = Some(self.rows[to]);
                    self.stepped.0 = true;
                }
                let (top, (from, height)) = (to as f32 * (ICON + 6.0 + ui.spacing().item_spacing.y), self.list_view);
                if step == 0 {
                    if changed || top < from || top + ICON > from + height {
                        offset = Some((top - height / 2.0).max(0.0));
                    }
                } else if top < from {
                    offset = Some(top);
                } else if top + ICON + 6.0 > from + height {
                    offset = Some(top + ICON + 10.0 - height);
                }
            }
            // lists that are still being read get another chance
            self.reveal &= waiting;
        }
        let areas = if self.f.tab == Tab::Quests { db.quests.as_ref().map(|q| q.areas()).unwrap_or_default() } else { vec![] };
        let chapters: Vec<(String, String)> = (0..essentials::pages()).map(essentials::page).collect();
        let mut area = egui::ScrollArea::vertical().id_salt(("rows", self.f.tab as u8, self.f.view as u8)).auto_shrink(false);
        if let Some(y) = offset {
            area = area.vertical_scroll_offset(y);
        }
        let done = area.show_rows(ui, ICON + 6.0, self.rows.len(), |ui, range| {
            for n in &self.rows[range] {
                let n = *n;
                let mut sub = String::new();
                let (name, icon, note, color, on) = match self.f.tab {
                    Tab::Items => {
                        let i = &r.items[n];
                        let note = match &i.weapon {
                            Some(w) => format!("{} {}", w.damage, w.damage_type),
                            None if !i.ac.is_empty() => format!("AC {}", i.ac.split(' ').next().unwrap_or_default()),
                            None => i.group.clone(),
                        };
                        (i.name.as_str(), i.icon.as_str(), note, rarity_color(i.rarity), self.open.item.as_ref() == Some(&i.id))
                    }
                    Tab::Spells => {
                        let s = &r.spells[n];
                        let note = if s.school.is_empty() { s.cost.clone() } else { level_name(s.level) };
                        (s.name.as_str(), s.icon.as_str(), note, Color32::from_gray(225), self.open.spell.as_ref() == Some(&s.id))
                    }
                    Tab::Classes => (db.classes[n].name.as_str(), "", format!("{} subclasses", db.classes[n].subclasses.len()), Color32::from_gray(225), self.open.class == n),
                    Tab::Feats => (db.feats[n].name.as_str(), "", String::new(), Color32::from_gray(225), self.open.feat == n),
                    Tab::Maps => {
                        let m = &db.places.as_ref().expect("has rows").maps[n];
                        (m.name.as_str(), "", m.act.to_string(), if m.waypoints.is_empty() { Color32::from_gray(225) } else { GOLD }, self.open.map == n)
                    }
                    Tab::Quests => {
                        let q = db.quests.as_ref().expect("has rows");
                        let act = |a: &str| if a.is_empty() { SEVERAL.to_string() } else { a.to_string() };
                        let plain = Color32::from_gray(225);
                        match self.f.view {
                            View::Quests => {
                                let x = &q.quests[n];
                                let color = if advice::advice(&x.id).is_some() { GOLD } else { plain };
                                (x.title.as_str(), "", act(x.act), color, self.open.quest.as_ref() == Some(&x.id))
                            }
                            View::Talks => {
                                let t = &q.talks[n];
                                sub = short(t.opening(), 48);
                                (t.title.as_str(), "", act(t.act), plain, self.open.talk == n)
                            }
                            View::People => {
                                let p = &q.people[n];
                                sub = [p.folk.title.as_str(), &p.folk.race, &p.class].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
                                (p.name.as_str(), "", if p.companion { "Companion".into() } else { act(p.act) }, if p.companion { GOLD } else { plain }, self.open.person.as_ref() == Some(&p.name))
                            }
                            View::Puzzles => {
                                sub = PUZZLES[n].area.into();
                                (PUZZLES[n].name, "", act(PUZZLES[n].act), plain, self.open.puzzle == n)
                            }
                            View::Missable => (if areas[n].1.is_empty() { "Elsewhere" } else { areas[n].1.as_str() }, "", act(areas[n].0), plain, self.open.area == n),
                        }
                    }
                    Tab::Essentials => {
                        let (name, note) = &chapters[n];
                        (name.as_str(), "", note.clone(), Color32::from_gray(225), self.open.essentials == n)
                    }
                    Tab::Builds => (BUILDS[n].who, "", minmax_name(&BUILDS[n]), Color32::from_gray(225), self.open.build == n),
                    _ => {
                        let c = &r.creatures[n];
                        let on = self.open.creature.as_ref().is_some_and(|o| o.0 == c.id && o.1 == c.name);
                        (c.name.as_str(), c.icon.as_str(), format!("{} HP", c.hp), Color32::from_gray(225), on)
                    }
                };
                if let Some(x) = self.notes.get(&n).filter(|x| x.0 != name) {
                    sub.clone_from(&x.0);
                }
                let (rect, hit) = ui.allocate_exact_size(vec2(ui.available_width(), ICON + 6.0 - ui.spacing().item_spacing.y), egui::Sense::click());
                if on || hit.hovered() {
                    let fill = if on { ui.visuals().selection.bg_fill } else { ui.visuals().widgets.hovered.weak_bg_fill };
                    ui.painter().rect_filled(rect, 4.0, fill);
                }
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(4.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                if matches!(self.f.tab, Tab::Items | Tab::Spells) {
                    self.icon(&mut ui, db, icon, ICON);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(note).small().color(DIM)).selectable(false));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if sub.is_empty() {
                            ui.add(egui::Label::new(RichText::new(name).color(color)).truncate().selectable(false));
                        } else {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add(egui::Label::new(RichText::new(name).color(color)).truncate().selectable(false));
                                ui.add(egui::Label::new(RichText::new(&sub).size(10.5).color(DIM)).truncate().selectable(false));
                            });
                        }
                    });
                });
                if hit.clicked() {
                    pick = Some(n);
                }
            }
        });
        self.list_view = (done.state.clamped_offset().y, done.inner_rect.height());
        if let Some(n) = pick {
            self.seek = self.notes.get(&n).filter(|x| !x.1.is_empty()).map(|x| (x.1.clone(), false));
            if let Some(q) = db.quests.as_ref().filter(|_| self.seek.is_none() && self.f.tab == Tab::Quests && self.f.view == View::Quests && self.filtered()) {
                self.seek = Some((q.quests[n].title.clone(), false));
            }
            match self.f.tab {
                Tab::Items => self.open.item = Some(r.items[n].id.clone()),
                Tab::Spells => self.open.spell = Some(r.spells[n].id.clone()),
                Tab::Classes => (self.open.class, self.open.subclass) = (n, None),
                Tab::Feats => self.open.feat = n,
                Tab::Creatures => self.open.creature = Some((r.creatures[n].id.clone(), r.creatures[n].name.clone())),
                Tab::Maps => (self.open.map, self.open.spot) = (n, None),
                Tab::Quests => match self.f.view {
                    View::Quests => self.open.quest = db.quests.as_ref().map(|q| q.quests[n].id.clone()),
                    View::Talks => self.open.talk = n,
                    View::People => self.open.person = db.quests.as_ref().map(|q| q.people[n].name.clone()),
                    View::Missable => self.open.area = n,
                    View::Puzzles => self.open.puzzle = n,
                },
                Tab::Essentials => self.open.essentials = n,
                Tab::Builds => self.open.build = n,
                Tab::Compare | Tab::Home => {}
            }
        }
    }

    /// Whether a row of the list is the page that's open.
    fn is_open(&self, r: &Rules, db: &Db, n: usize) -> bool {
        let o = &self.open;
        match self.f.tab {
            Tab::Items => o.item.as_ref() == Some(&r.items[n].id),
            Tab::Spells => o.spell.as_ref() == Some(&r.spells[n].id),
            Tab::Creatures => o.creature.as_ref().is_some_and(|c| c.0 == r.creatures[n].id && c.1 == r.creatures[n].name),
            Tab::Classes => o.class == n,
            Tab::Feats => o.feat == n,
            Tab::Maps => o.map == n,
            Tab::Builds => o.build == n,
            Tab::Essentials => o.essentials == n,
            Tab::Quests => match self.f.view {
                View::Quests => db.quests.as_ref().is_some_and(|q| o.quest.as_ref() == Some(&q.quests[n].id)),
                View::Talks => o.talk == n,
                View::People => db.quests.as_ref().is_some_and(|q| o.person.as_ref() == Some(&q.people[n].name)),
                View::Missable => o.area == n,
                View::Puzzles => o.puzzle == n,
            },
            Tab::Compare | Tab::Home => false,
        }
    }

    // ------------------------------------------------------- shared parts

    pub fn title(&self, ui: &mut Ui, db: &Db, name: &str, icon: &str, color: Color32, under: &str) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if db.icons.contains_key(icon) {
                self.icon(ui, db, icon, 64.0);
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(name).size(24.0).strong().color(color));
                ui.label(RichText::new(under).color(DIM));
            });
        });
        ui.add_space(6.0);
    }

    /// Passives with their tooltips. Hidden ones are left out, as in the game.
    fn passives(&self, ui: &mut Ui, db: &Db, r: &Rules, ids: &[String]) {
        for p in ids.iter().filter_map(|p| db.passive(r, p)) {
            ui.horizontal_top(|ui| {
                self.icon(ui, db, &p.icon, 32.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&p.name).strong());
                    if !p.text.is_empty() {
                        ui.label(&p.text);
                    }
                });
            });
            ui.add_space(4.0);
        }
    }

    fn spell_links(&mut self, ui: &mut Ui, db: &Db, r: &Rules, ids: &[String]) {
        for id in ids {
            let Some(s) = r.spell_at.get(id).map(|i| &r.spells[*i]) else { continue };
            ui.horizontal(|ui| {
                self.icon(ui, db, &s.icon, 24.0);
                if ui.link(&s.name).on_hover_text(&s.text).clicked() {
                    self.visit(Tab::Spells, |o| o.spell = Some(s.id.clone()));
                }
                let note: Vec<&str> = [s.cost.as_str(), s.cooldown.as_str()].into_iter().filter(|x| !x.is_empty()).collect();
                ui.label(RichText::new(note.join(", ")).small().color(DIM));
            });
        }
    }

    fn honour_box(&self, ui: &mut Ui, db: &Db, kind: &str, id: &str) {
        let changes = db.honour_changes(kind, id);
        if changes.is_empty() {
            return;
        }
        heading(ui, "Changed in Honour mode");
        ui.label(RichText::new("As written in the game's files").small().color(DIM));
        egui::Grid::new("honour").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
            for (field, a, b) in changes {
                // lists: only what was added or removed
                let (x, y) = (text::split(&a, ';'), text::split(&b, ';'));
                let only = |v: &[&str], other: &[&str]| v.iter().filter(|s| !s.is_empty() && !other.contains(s)).copied().collect::<Vec<_>>().join("; ");
                let (gone, new) = (only(&x, &y), only(&y, &x));
                if gone.is_empty() && new.is_empty() {
                    continue;
                }
                ui.label(RichText::new(text::words(&field)).color(DIM));
                ui.vertical(|ui| {
                    if !gone.is_empty() {
                        ui.add(egui::Label::new(RichText::new(format!("- {gone}")).color(Color32::from_rgb(235, 130, 110))).wrap());
                    }
                    if !new.is_empty() {
                        ui.add(egui::Label::new(RichText::new(format!("+ {new}")).color(GOOD)).wrap());
                    }
                });
                ui.end_row();
            }
        });
    }

    pub fn id_line(ui: &mut Ui, id: &str) {
        ui.add_space(12.0);
        ui.label(RichText::new(format!("Internal name: {id}")).small().color(DIM));
    }

    // ------------------------------------------------------------- pages

    fn item_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let Some(i) = self.open.item.as_ref().and_then(|id| r.item_at.get(id)).map(|i| &r.items[*i]) else { return self.nothing(ui, db, "an item") };
        self.title(ui, db, &i.name, &i.icon, rarity_color(i.rarity), &format!("{} · {}", i.rarity.label(), i.group));
        if matches!(i.kind, "Weapon" | "Armor") {
            let at = self.compare.iter().position(|c| *c == i.id);
            let label = if at.is_some() { "Remove from compare" } else { "Add to compare" };
            if ui.add_enabled(at.is_some() || self.compare.len() < 6, egui::Button::new(label)).clicked() {
                match at {
                    Some(n) => drop(self.compare.remove(n)),
                    None => self.compare.push(i.id.clone()),
                }
            }
            ui.add_space(6.0);
        }
        let mut flow = self.flow(ui, db, 400.0, 3);
        flow.part(ui, |ui| {
            egui::Grid::new("item").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                for (name, value) in facts(i) {
                    row(ui, name, &value);
                }
            });
        });
        if !i.uses.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "What it does");
                for (_, text) in &i.uses {
                    ui.label(text);
                }
                if !i.use_cost.is_empty() {
                    ui.label(RichText::new(format!("Takes: {}", i.use_cost)).color(DIM));
                }
            });
        }
        if !i.boosts.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "Bonuses");
                for b in &i.boosts {
                    ui.label(format!("• {b}"));
                }
            });
        }
        if i.passives.iter().any(|p| db.passive(r, p).is_some()) {
            flow.part(ui, |ui| {
                heading(ui, "Effects");
                self.passives(ui, db, r, &i.passives);
            });
        }
        let statuses: Vec<_> = i.statuses.iter().filter_map(|s| db.status(r, s)).collect();
        if !statuses.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "While equipped");
                for s in statuses {
                    ui.label(RichText::new(&s.name).strong());
                    ui.label(&s.text);
                }
            });
        }
        if i.spells.iter().any(|s| r.spell_at.contains_key(s)) {
            flow.part(ui, |ui| {
                heading(ui, "Gives");
                self.spell_links(ui, db, r, &i.spells);
            });
        }
        if !i.text.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "Description");
                ui.label(RichText::new(&i.text).italics());
            });
        }
        flow.part(ui, |ui| self.where_to(ui, db, i));
        if i.weapon.is_some() {
            flow.part(ui, |ui| self.calculator(ui, i));
        }
        flow.part(ui, |ui| self.honour_box(ui, db, i.kind, &i.id));
        flow.finish(ui);
        Self::id_line(ui, &i.id);
    }

    fn where_to(&mut self, ui: &mut Ui, db: &Db, i: &Item) {
        heading(ui, "Where to get it");
        let Some(p) = &db.places else {
            if self.finding.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Reading the level files...").color(DIM));
                });
            } else {
                ui.label(RichText::new("The level files couldn't be read").color(DIM));
            }
            return;
        };
        // some things are in thousands of places, so this isn't redone every frame
        if self.found.as_ref().is_none_or(|f| f.0 != i.id) {
            self.found = Some((i.id.clone(), p.of(&i.id, &i.category)));
        }
        let all = self.found.as_ref().map(|f| f.1.clone()).unwrap_or_default();
        if all.is_empty() {
            ui.label(RichText::new("No source found in the files. It may come from a conversation, or be unused.").color(DIM));
            return;
        }
        let (sure, luck): (Vec<Find>, Vec<Find>) = all.into_iter().partition(|f| f.chance.is_some_and(|c| c > 0.999));
        // a quest to open once the list is drawn
        let open = std::cell::Cell::new(None);
        let show = std::cell::Cell::new(None);
        let puzzle = std::cell::Cell::new(None);
        let lines = |ui: &mut Ui, v: &[Find]| {
            for f in v {
                let place = &p.places[f.place as usize];
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let quests = db.quests.as_ref();
                    let link = |ui: &mut Ui, i: usize, name: &str| {
                        if ui.link(name).on_hover_text("Open the quest").clicked() {
                            open.set(Some(i));
                        }
                    };
                    match quests.and_then(|q| q.quest(&place.quest)) {
                        Some(i) => {
                            ui.label("• Quest reward:");
                            link(ui, i, &place.who);
                        }
                        None => {
                            ui.label(source(place));
                        }
                    }
                    // an empty label would put what follows on top of what's before
                    let at = spot(place);
                    if !at.is_empty() {
                        match place.map.zip(place.at) {
                            Some(x) => {
                                if ui.link(RichText::new(at).color(DIM)).on_hover_text("Show on the map").clicked() {
                                    show.set(Some(x));
                                }
                            }
                            None => {
                                ui.label(RichText::new(at).color(DIM));
                            }
                        }
                    }
                    if let Some((q, v)) = quests.and_then(|q| Some((q, q.scripts.get(&place.script)?))) {
                        ui.label(RichText::new("· likely quest:").color(DIM));
                        for i in v {
                            link(ui, *i, &q.quests[*i].title);
                        }
                    }
                    if let Some(c) = f.chance.filter(|c| *c <= 0.999) {
                        let c = c * 100.0;
                        ui.label(RichText::new(if c < 1.0 { "under 1%".to_string() } else { format!("{c:.0}%") }).color(GOLD));
                    }
                    if f.from_level > 1 {
                        ui.label(RichText::new(format!("from level {}", f.from_level)).color(DIM));
                    }
                });
                if let Some(l) = place.lock.map(|l| &p.locks[l as usize]) {
                    locked(ui, p, l, &show);
                }
                if let Some(n) = puzzles::before(&place.area) {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(12.0);
                        ui.label(RichText::new("Behind a puzzle:").color(DIM));
                        if ui.link(PUZZLES[n].name).on_hover_text("See the answer").clicked() {
                            puzzle.set(Some(n));
                        }
                    });
                }
            }
        };
        const FEW: usize = 8;
        let part = |ui: &mut Ui, id: &str, v: &[Find]| {
            lines(ui, &v[..v.len().min(FEW)]);
            if v.len() > FEW {
                egui::CollapsingHeader::new(format!("{} more places", v.len() - FEW)).id_salt((id, &i.id)).show(ui, |ui| {
                    lines(ui, &v[FEW..v.len().min(200)]);
                    if v.len() > 200 {
                        ui.label(RichText::new(format!("and {} more", v.len() - 200)).color(DIM));
                    }
                });
            }
        };
        part(ui, "sure", &sure);
        if !luck.is_empty() {
            let title = format!("Random loot in {} places", luck.len());
            if sure.is_empty() {
                ui.label(RichText::new(title).strong());
                part(ui, "luck", &luck);
            } else {
                egui::CollapsingHeader::new(title).id_salt(("luck", &i.id)).show(ui, |ui| part(ui, "luck more", &luck));
            }
        }
        if let Some((m, at)) = show.get() {
            self.visit(Tab::Maps, |o| (o.map, o.spot) = (m as usize, Some(at)));
        }
        if let Some(n) = puzzle.get() {
            self.visit(Tab::Quests, |o| (o.view, o.puzzle) = (View::Puzzles, n));
        }
        if let Some(i) = open.get() {
            let id = db.quests.as_ref().map(|q| q.quests[i].id.clone());
            self.visit(Tab::Quests, |o| (o.view, o.quest) = (View::Quests, id));
        }
    }

    fn calculator(&mut self, ui: &mut Ui, i: &Item) {
        let Some(w) = &i.weapon else { return };
        let a = &mut self.attack;
        heading(ui, "Hit chance and damage");
        egui::Grid::new("fields").num_columns(6).spacing([7.0, 6.0]).show(ui, |ui| {
            let mut n = 0;
            let mut field = |name: &str, v: &mut i32, range: std::ops::RangeInclusive<i32>, hint: &str| {
                ui.label(RichText::new(name).color(DIM));
                ui.add(egui::DragValue::new(v).range(range)).on_hover_text(hint);
                n += 1;
                if n % 3 == 0 {
                    ui.end_row();
                }
            };
            let ability = if w.finesse {
                "STR/DEX modifier"
            } else if w.ranged {
                "DEX modifier"
            } else {
                "STR modifier"
            };
            field(ability, &mut a.ability, -5..=10, "Added to hit and damage. 16 is +3, 18 is +4, 20 is +5");
            field("Proficiency", &mut a.proficiency, 0..=6, "+2 at level 1, +3 at 5, +4 at 9. 0 if you aren't proficient");
            field("Other to hit", &mut a.hit, -20..=20, "Bless is about +2, Great Weapon Master is -5");
            field("Other damage", &mut a.damage, -20..=50, "Great Weapon Master is +10");
            field("Enemy AC", &mut a.ac, 1..=40, "Examine an enemy in game to see it");
            field("Crits from", &mut a.crit, 2..=20, "Usually 20");
            field("Attacks", &mut a.attacks, 1..=10, "How many times you attack");
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut a.edge, Edge::None, "Normal");
            ui.selectable_value(&mut a.edge, Edge::Advantage, "Advantage");
            ui.selectable_value(&mut a.edge, Edge::Disadvantage, "Disadvantage");
            if !w.versatile.is_empty() {
                ui.checkbox(&mut a.both_hands, "Two hands");
            }
        });
        let dice = if a.both_hands && !w.versatile.is_empty() { &w.versatile } else { &w.damage };
        let Some((mut rolled, mut flat)) = calc::halves(dice) else { return };
        let mut skipped = vec![];
        for (d, t) in &w.extra {
            match calc::halves(d) {
                Some((x, y)) => (rolled, flat) = (rolled + x, flat + y),
                None => skipped.push(format!("{d} {t}")),
            }
        }
        flat += (w.enchantment + a.ability + a.damage) as f64;
        let bonus = a.ability + a.proficiency + a.hit + w.enchantment;
        let (hit, crit) = calc::chances(bonus, a.ac, a.crit, a.edge);
        let each = calc::per_attack(rolled, flat, hit, crit);
        ui.add_space(6.0);
        egui::Grid::new("calc").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
            row(ui, "To hit", &format!("{:.0}% ({bonus:+} against AC {})", hit * 100.0, a.ac));
            row(ui, "Crit", &format!("{:.1}%", crit * 100.0));
            row(ui, "Average hit", &format!("{:.1}", (rolled + flat).max(0.0)));
            ui.label(RichText::new("Average with misses and crits").color(DIM));
            let all = if a.attacks > 1 { format!("{:.1} ({each:.1} each)", each * a.attacks as f64) } else { format!("{each:.1}") };
            ui.label(RichText::new(all).strong().color(GOOD));
            ui.end_row();
        });
        ui.label(RichText::new("Counts the dice, enchantment and always-on extra damage. Not the effects above, or enemy resistances.").small().color(DIM));
        if !skipped.is_empty() {
            ui.label(RichText::new(format!("Also not counted: {}", skipped.join(", "))).small().color(DIM));
        }
    }

    fn spell_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let Some(s) = self.open.spell.as_ref().and_then(|id| r.spell_at.get(id)).map(|i| &r.spells[*i]) else { return self.nothing(ui, db, "a spell") };
        let under = if s.school.is_empty() { "Action or ability".to_string() } else { format!("{} · {}", level_name(s.level), s.school) };
        self.title(ui, db, &s.name, &s.icon, Color32::WHITE, &under);
        if !s.text.is_empty() {
            ui.label(&s.text);
            ui.add_space(8.0);
        }
        let mut flow = self.flow(ui, db, 400.0, 3);
        flow.part(ui, |ui| {
            egui::Grid::new("spell").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| spell_rows(ui, s));
        });
        if !s.upcast.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "With a higher slot");
                if !s.upcast_text.is_empty() {
                    ui.label(&s.upcast_text);
                }
                if s.upcast.iter().any(|u| !u.damage.is_empty() || !u.targets.is_empty()) {
                    egui::Grid::new("upcast").num_columns(3).striped(true).spacing([24.0, 6.0]).show(ui, |ui| {
                        for u in &s.upcast {
                            ui.label(RichText::new(format!("Level {}", u.level)).color(DIM));
                            ui.label(u.damage.join(", "));
                            ui.label(&u.targets);
                            ui.end_row();
                        }
                    });
                }
            });
        }
        if !s.versions.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "Versions");
                self.spell_links(ui, db, r, &s.versions);
            });
        }
        if !s.classes.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "Who can learn it");
                for (class, level) in &s.classes {
                    ui.label(format!("• {class}, from class level {level}"));
                }
            });
        }
        let givers: Vec<&Item> = r.items.iter().filter(|i| !i.spare && i.spells.contains(&s.id)).take(40).collect();
        // a dozen at a time, so a long list can go on in the next column
        for (n, some) in givers.chunks(12).enumerate() {
            flow.part(ui, |ui| {
                if n == 0 {
                    heading(ui, "Items that give it");
                }
                for i in some {
                    ui.horizontal(|ui| {
                        self.icon(ui, db, &i.icon, 24.0);
                        if ui.link(RichText::new(&i.name).color(rarity_color(i.rarity))).on_hover_ui(|ui| self.item_tip(ui, db, i)).clicked() {
                            self.f.kind = kind_of(i);
                            self.visit(Tab::Items, |o| o.item = Some(i.id.clone()));
                        }
                    });
                }
            });
        }
        flow.part(ui, |ui| self.honour_box(ui, db, "SpellData", &s.id));
        flow.finish(ui);
        Self::id_line(ui, &s.id);
    }

    fn class_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let Some(c) = db.classes.get(self.open.class) else { return self.nothing(ui, db, "a class") };
        let sub = self.open.subclass.and_then(|s| c.subclasses.get(s));
        let casting = if c.casting.is_empty() { String::new() } else { format!(" · casts with {}", c.casting) };
        self.title(ui, db, &c.name, "", Color32::WHITE, &format!("{} HP at level 1, +{} per level, plus Constitution · {}{casting}", c.hp.0, c.hp.1, c.ability));
        ui.label(&c.text);
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.open.subclass, None, "Class only");
            for (i, s) in c.subclasses.iter().enumerate() {
                ui.selectable_value(&mut self.open.subclass, Some(i), &s.name);
            }
        });
        if let Some(s) = sub {
            ui.add_space(6.0);
            ui.label(RichText::new(&s.text).italics());
        }
        let mut flow = self.flow(ui, db, 380.0, 4);
        for level in 1..=12 {
            let rows: Vec<(&Class, &Level)> = [Some(c), sub].into_iter().flatten().flat_map(|x| x.levels.iter().filter(move |l| l.level == level).map(move |l| (x, l))).collect();
            if rows.is_empty() {
                continue;
            }
            flow.part(ui, |ui| {
                heading(ui, &format!("Level {level}"));
                ui.indent(level, |ui| {
                    for (n, (owner, l)) in rows.into_iter().enumerate() {
                        if !std::ptr::eq(owner, c) {
                            ui.label(RichText::new(&owner.name).small().color(GOLD));
                        }
                        if l.subclass {
                            ui.label("• Choose a subclass");
                        }
                        if l.feat {
                            ui.label("• Choose a feat");
                        }
                        for b in &l.boosts {
                            ui.label(format!("• {b}"));
                        }
                        self.passives(ui, db, r, &l.passives);
                        let gone: Vec<String> = l.removed.iter().filter_map(|p| db.passive(r, p)).map(|p| p.name).collect();
                        if !gone.is_empty() {
                            ui.label(RichText::new(format!("Replaces: {}", gone.join(", "))).color(DIM));
                        }
                        self.picks(ui, db, r, &l.picks, (level, n));
                    }
                });
            });
        }
        flow.finish(ui);
    }

    fn picks(&mut self, ui: &mut Ui, db: &Db, r: &Rules, picks: &[(String, Vec<String>)], salt: (u32, usize)) {
        for (n, (what, from)) in picks.iter().enumerate() {
            if from.is_empty() {
                ui.label(format!("• {what}"));
                continue;
            }
            let few = from.len() <= 3 && what == "Learns";
            egui::CollapsingHeader::new(format!("{what} ({})", from.len())).id_salt((salt, n)).default_open(few).show(ui, |ui| {
                self.spell_links(ui, db, r, from);
                self.passives(ui, db, r, from);
            });
        }
    }

    fn feat_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let Some(f) = db.feats.get(self.open.feat) else { return self.nothing(ui, db, "a feat") };
        self.title(ui, db, &f.name, "", Color32::WHITE, "Feat");
        ui.label(&f.text);
        let mut flow = self.flow(ui, db, 400.0, 2);
        if f.passives.iter().any(|p| db.passive(r, p).is_some_and(|p| !p.text.is_empty())) {
            flow.part(ui, |ui| {
                heading(ui, "Gives");
                self.passives(ui, db, r, &f.passives);
            });
        }
        if !f.picks.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "Choices");
                self.picks(ui, db, r, &f.picks, (0, 0));
            });
        }
        flow.finish(ui);
    }

    fn creature_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let find = |(id, name): &(String, String)| r.creatures.iter().find(|c| c.id == *id && c.name == *name);
        let Some(c) = self.open.creature.as_ref().and_then(find) else { return self.nothing(ui, db, "a creature") };
        self.title(ui, db, &c.name, "", Color32::WHITE, if c.unnamed { "Internal name only" } else { "" });
        let mut flow = self.flow(ui, db, 400.0, 3);
        flow.part(ui, |ui| {
            egui::Grid::new("hp").num_columns(3).spacing([28.0, 4.0]).show(ui, |ui| {
                for (name, percent) in [("Explorer", c.hp_easy), ("Balanced", 100), (if self.f.honour { "Honour" } else { "Tactician" }, c.hp_hard)] {
                    ui.vertical(|ui| {
                        ui.set_width(90.0);
                        ui.label(RichText::new(name).color(DIM));
                        ui.label(RichText::new(format!("{} HP", c.hp * percent / 100)).size(18.0).strong());
                    });
                }
                ui.end_row();
            });
            ui.add_space(8.0);
            egui::Grid::new("abilities").num_columns(6).spacing([22.0, 2.0]).show(ui, |ui| {
                for a in ABILITIES {
                    ui.label(RichText::new(a).color(DIM));
                }
                ui.end_row();
                for a in c.abilities {
                    ui.label(format!("{a} ({:+})", modifier(a)));
                }
                ui.end_row();
            });
            ui.add_space(8.0);
            egui::Grid::new("creature").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| creature_rows(ui, c));
        });
        flow.part(ui, |ui| {
            if let Some(p) = &db.places {
                let mut spots: Vec<String> = p.people.get(&c.id).into_iter().flatten().filter(|x| x.0 == c.name).map(|x| spot(&p.places[x.3 as usize])).collect();
                spots.sort();
                spots.dedup();
                if !spots.is_empty() {
                    heading(ui, "Where");
                    for s in spots.iter().take(12) {
                        ui.label(format!("• {s}"));
                    }
                    if spots.len() > 12 {
                        ui.label(RichText::new(format!("and {} more", spots.len() - 12)).color(DIM));
                    }
                }
            }
        });
        flow.part(ui, |ui| {
            if !c.resistances.is_empty() {
                heading(ui, "Damage types");
                egui::Grid::new("resist").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
                    for (t, v) in &c.resistances {
                        ui.label(t);
                        let color = if v.contains("Vulnerable") {
                            GOOD
                        } else if v.contains("Immune") {
                            Color32::from_rgb(235, 130, 110)
                        } else {
                            Color32::from_rgb(230, 190, 110)
                        };
                        ui.colored_label(color, v);
                        ui.end_row();
                    }
                });
            }
        });
        flow.part(ui, |ui| {
            if !c.boosts.is_empty() {
                heading(ui, "Bonuses");
                for b in &c.boosts {
                    ui.label(format!("• {b}"));
                }
            }
        });
        flow.part(ui, |ui| {
            if c.passives.iter().any(|p| db.passive(r, p).is_some()) {
                heading(ui, "Features");
                self.passives(ui, db, r, &c.passives);
            }
        });
        flow.part(ui, |ui| {
            let extra: Vec<_> = c
                .difficulty
                .iter()
                .filter_map(|(when, s)| {
                    let boosts: Vec<String> = text::split(r.stats.get("StatusData", s, "Boosts"), ';').into_iter().filter_map(|b| text::boost(b, &db.common.maps)).collect();
                    let passives: Vec<String> = r.stats.get("StatusData", s, "Passives").split(';').map(|p| p.trim().to_string()).filter(|p| db.passive(r, p).is_some()).collect();
                    (!boosts.is_empty() || !passives.is_empty()).then_some((when, boosts, passives))
                })
                .collect();
            if !extra.is_empty() {
                heading(ui, "By difficulty");
                for (when, boosts, passives) in extra {
                    if !boosts.is_empty() {
                        ui.label(format!("{when}: {}", boosts.join(", ")));
                    }
                    if !passives.is_empty() {
                        ui.label(format!("{when} adds:"));
                        self.passives(ui, db, r, &passives);
                    }
                }
            }
        });
        flow.part(ui, |ui| self.honour_box(ui, db, "Character", &c.id));
        flow.finish(ui);
        Self::id_line(ui, &c.id);
    }

    /// What the game shows when you point at an item.
    pub fn item_tip(&self, ui: &mut Ui, db: &Db, i: &Item) {
        self.item_card(ui, db, i);
        ui.label(RichText::new("Click for where to get it").small().color(DIM));
    }

    pub fn item_card(&self, ui: &mut Ui, db: &Db, i: &Item) {
        let r = db.rules(self.f.honour);
        ui.set_max_width(380.0);
        ui.horizontal(|ui| {
            self.icon(ui, db, &i.icon, 44.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(&i.name).size(16.0).strong().color(rarity_color(i.rarity)));
                ui.label(RichText::new(format!("{} · {}", i.rarity.label(), i.group)).small().color(DIM));
            });
        });
        ui.separator();
        for (_, t) in &i.uses {
            ui.label(t);
        }
        // the game has no words for what some tools and bombs do
        if i.uses.is_empty()
            && let Some(n) = essentials::GROUPS.iter().flat_map(|g| g.needs).find(|n| n.item == i.name)
        {
            ui.label(n.why);
        }
        if !i.use_cost.is_empty() {
            ui.label(RichText::new(format!("Takes: {}", i.use_cost)).small().color(DIM));
        }
        if let Some(w) = &i.weapon {
            ui.label(RichText::new(format!("{}{} {}", w.damage, if w.enchantment > 0 { format!(" + {}", w.enchantment) } else { String::new() }, w.damage_type)).strong());
        }
        if !i.ac.is_empty() {
            ui.label(RichText::new(format!("Armour class {}", i.ac)).strong());
        }
        for b in &i.boosts {
            ui.label(format!("• {b}"));
        }
        for p in i.passives.iter().filter_map(|p| db.passive(r, p)).chain(i.statuses.iter().filter_map(|s| db.status(r, s))) {
            ui.label(RichText::new(&p.name).strong().color(GOLD));
            ui.label(&p.text);
        }
        if i.uses.is_empty() {
            for s in i.spells.iter().filter_map(|s| r.spell_at.get(s)).map(|s| &r.spells[*s]) {
                ui.label(RichText::new(format!("Gives {}", s.name)).color(GOLD));
            }
        }
        if !i.text.is_empty() {
            ui.label(RichText::new(&i.text).italics().size(12.0).color(DIM));
        }
    }

    pub fn item_link(&mut self, ui: &mut Ui, db: &Db, i: &Item) {
        self.icon(ui, db, &i.icon, 24.0);
        if ui.link(RichText::new(&i.name).color(rarity_color(i.rarity))).on_hover_ui(|ui| self.item_tip(ui, db, i)).clicked() {
            self.f.kind = kind_of(i);
            self.visit(Tab::Items, |o| o.item = Some(i.id.clone()));
        }
        if let Some((_, place)) = db.places.as_ref().and_then(|p| minmax::first(p, i)) {
            // on one line, the whole story when you point at it
            let from = format!("{} · {}", source(place).trim_start_matches("• "), spot(place));
            ui.add(egui::Label::new(RichText::new(&from).small().color(DIM)).truncate()).on_hover_text(from);
        }
    }

    /// A tick box, the item and how many to keep.
    fn need(&mut self, ui: &mut Ui, db: &Db, n: &essentials::Need, i: &Item) {
        let mut on = self.have.contains(n.item);
        if ui.checkbox(&mut on, "").on_hover_text("Got it").changed() {
            if on {
                self.have.insert(n.item.into())
            } else {
                self.have.remove(n.item)
            };
        }
        self.icon(ui, db, &i.icon, 28.0);
        if ui.link(RichText::new(&i.name).size(15.0).color(rarity_color(i.rarity))).on_hover_ui(|ui| self.item_tip(ui, db, i)).clicked() {
            self.f.kind = kind_of(i);
            self.visit(Tab::Items, |o| o.item = Some(i.id.clone()));
        }
    }

    fn seller(&mut self, ui: &mut Ui, s: &Seller, name: bool) {
        if name && let Some((m, at)) = s.place.map.zip(s.place.at) {
            if ui.link(RichText::new(s.who).size(12.5)).on_hover_text(format!("{}, show on the map", s.place.area)).clicked() {
                self.visit(Tab::Maps, |o| (o.map, o.spot) = (m as usize, Some(at)));
            }
        } else if name {
            ui.label(RichText::new(s.who).size(12.5));
        }
        let much = match s.chance {
            None => "sometimes".to_string(),
            Some(c) if c > 0.99 && s.amount >= 1.5 => format!("about {:.0}", s.amount),
            Some(c) if c > 0.99 => "always".to_string(),
            Some(c) => format!("{:.0}%", c * 100.0),
        };
        let level = if s.from_level > 1 { format!(", from level {}", s.from_level) } else { String::new() };
        ui.label(RichText::new(format!("{much}{level}")).size(12.5).color(DIM));
    }

    fn essentials_page(&mut self, ui: &mut Ui, db: &Db) {
        let n = self.open.essentials.min(essentials::pages() - 1);
        let find = |name: &str| db.normal.items.iter().find(|i| i.name == name && !i.spare);
        let Some(g) = essentials::GROUPS.get(n) else {
            self.shop_page(ui, db, essentials::SHOPS[n - essentials::GROUPS.len()]);
            return;
        };
        self.title(ui, db, g.name, "", Color32::WHITE, g.about);
        if ui.button("Untick all").clicked() {
            for x in g.needs {
                self.have.remove(x.item);
            }
        }
        let mut flow = self.flow(ui, db, 390.0, 4);
        for x in g.needs {
            let Some(i) = find(x.item) else { continue };
            flow.part(ui, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    self.need(ui, db, x, i);
                    if !x.keep.is_empty() {
                        ui.label(RichText::new(format!("keep {}", x.keep)).strong().color(GOLD));
                    }
                });
                ui.indent(("need", x.item), |ui| {
                    ui.label(x.why);
                    let Some(p) = &db.places else { return };
                    if let Some(r) = p.recipe(&i.id) {
                        ui.label(RichText::new(format!("Brew it: {r}")).size(12.5).color(Color32::from_rgb(150, 200, 170)));
                    }
                    if !x.buy {
                        return;
                    }
                    let stock = p.stock(i);
                    for act in essentials::SHOPS {
                        let here: Vec<&Seller> = stock.iter().filter(|s| s.act == act).take(3).collect();
                        if here.is_empty() {
                            continue;
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(RichText::new(act).size(12.5).color(GOLD));
                            for s in here {
                                self.seller(ui, s, true);
                                ui.add_space(8.0);
                            }
                        });
                    }
                });
            });
        }
        flow.finish(ui);
        if db.places.is_none() && self.finding.is_some() {
            ui.label(RichText::new("Finding who sells what...").color(DIM));
        }
    }

    /// Every trader of an act, with the essentials they have.
    fn shop_page(&mut self, ui: &mut Ui, db: &Db, act: &'static str) {
        self.title(ui, db, &format!("Restock in {}", act.to_lowercase()), "", Color32::WHITE, "Traders get new potions, scrolls and supplies after every long rest and every level-up");
        let Some(p) = &db.places else {
            ui.label(RichText::new("Finding who sells what...").color(DIM));
            return;
        };
        ui.checkbox(&mut self.only_missing, "Only what isn't ticked yet");
        let mut by: Vec<(&str, Vec<(&essentials::Need, &Item, Seller)>)> = vec![];
        for x in essentials::shopping().filter(|x| !self.only_missing || !self.have.contains(x.item)) {
            let Some(i) = db.normal.items.iter().find(|i| i.name == x.item && !i.spare) else { continue };
            for s in p.stock(i).into_iter().filter(|s| s.act == act && s.chance.is_none_or(|c| c >= 0.3)) {
                match by.iter_mut().find(|b| b.0 == s.who) {
                    Some(b) => b.1.push((x, i, s)),
                    None => by.push((s.who, vec![(x, i, s)])),
                }
            }
        }
        by.retain(|b| b.1.len() > 1);
        // things they're sure to have count most
        let worth = |b: &(&str, Vec<(&essentials::Need, &Item, Seller)>)| b.1.iter().map(|x| x.2.chance.unwrap_or(0.2)).sum::<f64>();
        by.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
        if by.is_empty() {
            ui.label(RichText::new("Everything is ticked off").color(DIM));
        }
        let mut flow = self.flow(ui, db, 350.0, 4);
        for (who, mut list) in by {
            list.sort_by(|a, b| b.2.chance.unwrap_or(0.0).total_cmp(&a.2.chance.unwrap_or(0.0)));
            flow.part(ui, |ui| {
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let place = list.iter().map(|x| x.2.place).find(|p| p.at.is_some()).unwrap_or(list[0].2.place);
                    ui.label(RichText::new(who).strong().size(16.0).color(GOLD));
                    match place.map.zip(place.at) {
                        Some((m, at)) => {
                            let area = if place.area.is_empty() { "on the map" } else { &place.area };
                            if ui.link(RichText::new(area).size(12.5)).on_hover_text("Show on the map").clicked() {
                                self.visit(Tab::Maps, |o| (o.map, o.spot) = (m as usize, Some(at)));
                            }
                        }
                        None => {
                            ui.label(RichText::new(&place.area).size(12.5).color(DIM));
                        }
                    }
                });
                // what they're likely to have first. The rest is a fold, and a prayer
                let sure = list.iter().filter(|x| x.2.chance.is_some_and(|c| c >= 0.5)).count().max(3).min(list.len());
                let mut lines = |ui: &mut Ui, some: &[(&essentials::Need, &Item, Seller)]| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (x, i, s) in some {
                        ui.horizontal(|ui| {
                            self.need(ui, db, x, i);
                            self.seller(ui, s, false);
                        });
                    }
                };
                lines(ui, &list[..sure]);
                if sure < list.len() {
                    egui::CollapsingHeader::new(RichText::new(format!("{} more they sometimes have", list.len() - sure)).size(12.5).color(DIM)).id_salt(("maybe", who)).show(ui, |ui| lines(ui, &list[sure..]));
                }
                ui.add_space(12.0);
            });
        }
        flow.finish(ui);
        ui.add_space(12.0);
        ui.label(RichText::new("Amounts are averages for a trader who's just restocked. \"Sometimes\" means it's drawn from a big mixed list").size(12.5).color(DIM));
    }

    pub fn rank_tables(&mut self, ui: &mut Ui, flow: &mut Flow, db: &Db, b: &Build, k: &Ranks) {
        let Some(style) = b.style else {
            flow.part(ui, |ui| {
                heading(ui, "Hardest hitting spells");
                egui::Grid::new("spells").num_columns(4).striped(true).spacing([20.0, 5.0]).show(ui, |ui| {
                    for h in ["", "Average", "Slot", "Area"] {
                        ui.label(RichText::new(h).color(DIM));
                    }
                    ui.end_row();
                    for (id, slot, d) in &k.spells {
                        let s = &db.normal.spells[db.normal.spell_at[id]];
                        if ui.link(&s.name).on_hover_text(&s.text).clicked() {
                            self.visit(Tab::Spells, |o| o.spell = Some(id.clone()));
                        }
                        ui.label(format!("{d:.0}"));
                        ui.label(format!("{slot}"));
                        ui.label(&s.area);
                        ui.end_row();
                    }
                });
                ui.label(RichText::new("All of a spell's dice on one target, before saves. Damage that repeats each turn counts once per listed part.").small().color(DIM));
            });
            return;
        };
        let find = |id: &str| db.normal.item_at.get(id).map(|i| &db.normal.items[*i]);
        flow.part(ui, |ui| {
            heading(ui, "Damage, from the game's numbers");
            ui.horizontal(|ui| {
                ui.label(RichText::new("Enemy AC").color(DIM));
                ui.add(egui::DragValue::new(&mut self.attack.ac).range(1..=40));
            });
            egui::Grid::new("damage").num_columns(4).striped(true).spacing([16.0, 5.0]).show(ui, |ui| {
                for h in ["Level", "First turn", "Each turn after", if style == Style::Blast { "" } else { "With" }] {
                    ui.label(RichText::new(h).color(DIM));
                }
                ui.end_row();
                for (level, id, d) in &k.levels {
                    ui.label(level.to_string());
                    ui.label(RichText::new(format!("{:.0}", d.opening)).strong().color(GOOD));
                    ui.label(format!("{:.0}", d.turn));
                    ui.label(find(id).map_or("", |i| i.name.as_str()));
                    ui.end_row();
                }
            });
        });
        // the gear list has its weapons, and the page has to end somewhere
        if b.balanced() {
            return;
        }
        if style != Style::Blast && db.places.is_none() {
            flow.part(ui, |ui| {
                heading(ui, "Best weapons by act");
                ui.label(RichText::new("Waiting for the item locations...").color(DIM));
            });
        }
        for (act, all) in k.weapons.iter().enumerate() {
            flow.part(ui, |ui| {
                if act == 0 {
                    heading(ui, "Best weapons by act");
                }
                ui.label(RichText::new(format!("By act {}", act + 1)).strong());
                for (id, d) in all {
                    if let Some(i) = find(id) {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{:.0}", d.turn)).strong().color(GOOD)).on_hover_text("Damage a turn at level 12");
                            self.item_link(ui, db, i);
                        });
                    }
                }
                ui.add_space(4.0);
            });
        }
        if !k.gear.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "Gear that adds damage");
                ui.label(RichText::new("What each one adds to a turn by itself, at level 12. There's only one of most of them, so if someone else has it, take the next. Green ones are in this plan").small().color(DIM));
                egui::Grid::new("adds").num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for (id, d, mine) in &k.gear {
                        if let Some(i) = find(id) {
                            ui.label(RichText::new(format!("+{d:.1}")).strong().color(if *mine { GOOD } else { DIM }));
                            ui.horizontal(|ui| self.item_link(ui, db, i));
                            ui.label(RichText::new(minmax::slot(i).map_or("", |s| s.0)).size(12.5).color(DIM));
                            ui.end_row();
                        }
                    }
                });
            });
        }
        flow.part(ui, |ui| {
            heading(ui, "Class splits compared");
            ui.label(RichText::new(format!("Every way to split 12 levels over {}, keeping {} {} or more. Total damage over three turns.", b.against.join(", "), b.keep.0, b.keep.1)).small().color(DIM));
            egui::Grid::new("splits").num_columns(4).striped(true).spacing([16.0, 5.0]).show(ui, |ui| {
                for h in ["", "3 turns", "First turn", "After"] {
                    ui.label(RichText::new(h).color(DIM));
                }
                ui.end_row();
                let own = b.split(12);
                for (n, (s, d)) in k.splits.iter().enumerate() {
                    let mine = *s == own;
                    let place = if mine { k.place + 1 } else { n + 1 };
                    let name = format!("{place}. {}{}", minmax::name(s), if mine { "  (this plan)" } else { "" });
                    ui.label(if mine { RichText::new(name).strong().color(GOLD) } else { RichText::new(name) });
                    ui.label(format!("{:.0}", d.fight()));
                    ui.label(format!("{:.0}", d.opening));
                    ui.label(format!("{:.0}", d.turn));
                    ui.end_row();
                }
            });
            if let Some((s, d)) = &k.free {
                let own = k.splits.iter().find(|x| x.0 == b.split(12)).map_or(d.fight(), |x| x.1.fight());
                ui.add_space(4.0);
                ui.label(RichText::new(format!("With no such rule, {} does {:.0}, {:.0}% more than this plan. It gives up what makes {} who they are", minmax::name(s), d.fight(), (d.fight() / own - 1.0) * 100.0, b.who.split(',').next().unwrap_or(b.who))).color(Color32::from_rgb(240, 190, 110)));
            }
            egui::CollapsingHeader::new("What the numbers count").id_salt("counts").show(ui, |ui| {
                for l in [
                    "Counted: this plan's gear by that act, weapon dice, enchantment, extra damage, ability, proficiency, Extra Attack, Action Surge, superiority dice, Rage, Sneak Attack, Archery, Dread Ambusher, Tavern Brawler, Divine Smite with the best slots, Quickened Eldritch Blast.",
                    "Great Weapon Master and Sharpshooter are used only when -5 to hit and +10 damage comes out ahead.",
                    "Effects that only work some of the time count for part: surrounded is half, hidden or obscured a third, hurt enemies most. Titanstring Bow counts with the club that makes Strength 19.",
                    "Assumed: no advantage unless the gear gives it, a stealth start for Assassin, Rage already on, Sneak Attack available, the first feat for the style's own feat and the rest for the main ability.",
                    "Not counted: Assassin's sure crits on surprised enemies, spells and charges from items, armour class, elixirs, other fighting styles, party buffs, resistances. Hover an item to read its effects.",
                ] {
                    ui.label(format!("• {l}"));
                }
            });
        });
    }

    // two swords enter. one sword leaves. the other goes in the camp chest forever
    fn compare_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let items: Vec<&Item> = self.compare.iter().filter_map(|id| r.item_at.get(id)).map(|i| &r.items[*i]).collect();
        if items.is_empty() {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| ui.label(RichText::new("Open a weapon or armour and press \"Add to compare\". Up to 6 side by side.").color(DIM)));
            return;
        }
        let best = |f: &dyn Fn(&Item) -> f64| items.iter().map(|i| f(i)).fold(f64::MIN, f64::max);
        let (top, top_ac) = (best(&|i| if i.weapon.is_some() { average(i) } else { f64::MIN }), best(&|i| if i.base_ac > 0 { i.base_ac as f64 } else { f64::MIN }));
        let mut remove = None;
        const W: f32 = 230.0;
        let cell = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
            ui.vertical(|ui| {
                ui.set_width(W);
                add(ui);
            });
        };
        egui::Grid::new("compare").num_columns(items.len() + 1).striped(true).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label("");
            for i in &items {
                cell(ui, &mut |ui| {
                    self.icon(ui, db, &i.icon, 48.0);
                    if ui.link(RichText::new(&i.name).strong().size(16.0).color(rarity_color(i.rarity))).clicked() {
                        remove = Some((i.id.clone(), false));
                    }
                    if ui.small_button("Remove").clicked() {
                        remove = Some((i.id.clone(), true));
                    }
                });
            }
            ui.end_row();
            if items.iter().any(|i| i.weapon.is_some()) {
                ui.label(RichText::new("Average hit").color(DIM)).on_hover_text("One hand, before your own bonuses");
                for i in &items {
                    let v = average(i);
                    let s = if i.weapon.is_some() { format!("{v:.1}") } else { String::new() };
                    ui.label(if v == top && items.iter().any(|x| x.weapon.is_some() && average(x) < top) { RichText::new(s).strong().color(GOOD) } else { RichText::new(s) });
                }
                ui.end_row();
            }
            let mut names: Vec<&str> = vec![];
            for (n, _) in items.iter().flat_map(|i| facts(i)) {
                if !names.contains(&n) {
                    names.push(n);
                }
            }
            for n in names {
                ui.label(RichText::new(n).color(DIM));
                for i in &items {
                    let v = facts(i).into_iter().find(|f| f.0 == n).map(|f| f.1).unwrap_or_default();
                    let win = n == "Armour class" && i.base_ac as f64 == top_ac && items.iter().any(|x| x.base_ac > 0 && (x.base_ac as f64) < top_ac);
                    cell(ui, &mut |ui| {
                        ui.label(if win { RichText::new(&v).strong().color(GOOD) } else { RichText::new(&v) });
                    });
                }
                ui.end_row();
            }
            ui.label(RichText::new("Bonuses").color(DIM));
            for i in &items {
                cell(ui, &mut |ui| i.boosts.iter().for_each(|b| drop(ui.label(format!("• {b}")))));
            }
            ui.end_row();
            ui.label(RichText::new("Effects").color(DIM));
            for i in &items {
                cell(ui, &mut |ui| {
                    for p in i.passives.iter().filter_map(|p| db.passive(r, p)) {
                        ui.label(RichText::new(&p.name).strong());
                        ui.label(&p.text);
                    }
                });
            }
            ui.end_row();
            ui.label(RichText::new("Gives").color(DIM));
            for i in &items {
                cell(ui, &mut |ui| {
                    for s in i.spells.iter().filter_map(|s| r.spell_at.get(s)).map(|s| &r.spells[*s]) {
                        ui.label(&s.name).on_hover_text(&s.text);
                    }
                });
            }
            ui.end_row();
        });
        match remove {
            Some((id, true)) => self.compare.retain(|c| *c != id),
            Some((id, false)) => {
                self.f.kind = kind_of(&r.items[r.item_at[&id]]);
                self.visit(Tab::Items, |o| o.item = Some(id));
            }
            None => {}
        }
    }
}

pub const SEVERAL: &str = "Several acts";
const BAD: Color32 = Color32::from_rgb(235, 120, 105);

// *Everyone Disapproves*
fn approval(ui: &mut Ui, o: &Outcome) {
    for (who, n) in &o.approval {
        ui.label(RichText::new(format!("{who} {n:+}")).size(12.5).color(if *n > 0 { GOOD } else { BAD }));
    }
}

fn check(roll: &(String, Option<i32>)) -> String {
    match roll.1 {
        Some(d) => format!("{} DC {d}", roll.0),
        None => format!("{} check", roll.0),
    }
}

/// The start of a long line.
fn short(s: &str, n: usize) -> String {
    let s = s.replace('\n', " ");
    if s.chars().count() <= n {
        return s;
    }
    let cut: String = s.chars().take(n).collect();
    format!("{}...", cut.rsplit_once(' ').map_or(cut.as_str(), |x| x.0).trim_end_matches([',', '.', ' ']))
}

fn paid(xp: Option<(i32, i32)>) -> String {
    match xp {
        Some((a, b)) if a == b => format!("{a} XP"),
        Some((a, b)) => format!("{a} to {b} XP by level"),
        None => String::new(),
    }
}

impl App {
    /// A part that stays shut until it's clicked, unless spoilers are on.
    fn quest_tab(&mut self, ui: &mut Ui, db: &Db) {
        let Some(q) = &db.quests else {
            ui.add_space(20.0);
            if self.finding.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Reading the journal and every conversation...").color(DIM));
                });
            } else {
                ui.label(RichText::new("The quests couldn't be read").color(DIM));
            }
            return;
        };
        match self.f.view {
            View::Quests => self.quest_page(ui, db, q),
            View::Talks => self.talk_page(ui, db, q),
            View::People => self.person_page(ui, db, q),
            View::Missable => self.missable_page(ui, db, q),
            View::Puzzles => self.puzzle_page(ui, db, q),
        }
    }

    pub fn talk_link(&mut self, ui: &mut Ui, q: &Quests, t: usize) {
        let talk = &q.talks[t];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui.link(&talk.title).on_hover_text("Read the whole conversation").clicked() {
                self.visit(Tab::Quests, |o| (o.view, o.talk) = (View::Talks, t));
            }
            self.talk_place(ui, q, t);
            let open = talk.opening();
            if !open.is_empty() {
                ui.label(RichText::new(format!("starts with \"{}\"", short(open, 60))).size(12.5).color(DIM));
            }
        });
    }

    /// Is this the text that was searched for?
    pub fn sought(&self, text: &str) -> bool {
        !text.is_empty() && self.seek.as_ref().is_some_and(|s| s.0 == text)
    }

    /// Brings the line that was searched for into view, once.
    pub fn found_line(&mut self, r: &egui::Response) {
        if let Some(s) = self.seek.as_mut().filter(|s| !s.1) {
            r.scroll_to_me(Some(egui::Align::Center));
            s.1 = true;
        }
    }

    /// "Name: what they say", with a button that plays it. `most` cuts long ones.
    fn said(&mut self, ui: &mut Ui, db: &Db, q: &Quests, s: &quests::Said, most: usize) {
        let playing = self.voice.as_ref().and_then(|v| v.now()).is_some_and(|n| n == s.line.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if let Some(v) = self.voice.as_ref().filter(|v| v.has.contains(&s.line.0)) {
                if sound_button(ui, playing, "").on_hover_text(if playing { "Stop" } else { "Play this line" }).clicked() {
                    if playing { v.stop() } else { v.play(vec![s.line.clone()]) }
                }
            }
            let who = if s.who.is_empty() { "They" } else { &s.who };
            self.person_link(ui, q, who, RichText::new(format!("{who}:")).strong().color(GOLD));
            let hit = self.seek.as_ref().is_some_and(|x| x.0 == s.shown());
            let look = |t: RichText| {
                let t = if s.who == "Narrator" { t.italics() } else { t };
                if playing {
                    t.background_color(Color32::from_rgb(70, 52, 24))
                } else if hit {
                    t.background_color(FOUND)
                } else {
                    t
                }
            };
            let label = self.rich(ui, db, q, &short(&s.text, most), None, look);
            if let Some(l) = label.filter(|_| hit) {
                self.found_line(&l);
            }
        });
    }

    pub fn sound_bar(&mut self, ui: &mut Ui) {
        let Some(v) = &mut self.voice else {
            let text = match &self.no_voice {
                Some(e) => format!("No voice lines: {e}"),
                None if self.finding.is_some() => "Finding the voice lines...".into(),
                None => return,
            };
            ui.label(RichText::new(text).size(12.5).color(DIM));
            return;
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new("Voice volume").size(12.5).color(DIM));
            let mut percent = self.volume * 100.0;
            if ui.add(egui::Slider::new(&mut percent, 0.0..=100.0).fixed_decimals(0).suffix("%")).changed() {
                self.volume = percent / 100.0;
                v.volume = self.volume;
            }
            if v.now().is_some() && ui.button("Stop").clicked() {
                v.stop();
            }
            if let Some(e) = v.error() {
                ui.label(RichText::new(e).size(12.5).color(BAD));
            }
        });
    }

    fn talk_place(&mut self, ui: &mut Ui, q: &Quests, t: usize) {
        let Some(p) = &q.talks[t].place else { return };
        match p.map.zip(p.at) {
            Some((m, at)) => {
                if ui.link(RichText::new(&p.area).size(12.5).color(DIM)).on_hover_text("Show on the map").clicked() {
                    self.visit(Tab::Maps, |o| (o.map, o.spot) = (m as usize, Some(at)));
                }
            }
            None => {
                ui.label(RichText::new(&p.area).size(12.5).color(DIM));
            }
        }
    }

    fn rewards(&mut self, ui: &mut Ui, db: &Db, v: &[(String, f64)]) {
        for (id, chance) in v {
            let Some(i) = db.normal.item_at.get(id).map(|i| &db.normal.items[*i]) else { continue };
            ui.horizontal(|ui| {
                self.icon(ui, db, &i.icon, 22.0);
                if ui.link(RichText::new(&i.name).color(rarity_color(i.rarity))).clicked() {
                    self.f.kind = kind_of(i);
                    self.visit(Tab::Items, |o| o.item = Some(i.id.clone()));
                }
                if *chance < 0.999 {
                    ui.label(RichText::new(format!("{:.0}%", chance * 100.0)).size(12.5).color(DIM));
                }
            });
        }
    }

    /// One conversation that leads to a step: who, their line, and what to answer.
    fn way(&mut self, ui: &mut Ui, db: &Db, q: &Quests, at: (usize, usize), t: usize) {
        let all = q.paths.get(&at).map_or(&[][..], |v| v);
        let talk = &q.talks[t];
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label("Talk to");
            if ui.link(RichText::new(&talk.title).strong()).on_hover_text("Read the whole conversation").clicked() {
                self.visit(Tab::Quests, |o| (o.view, o.talk) = (View::Talks, t));
            }
            self.talk_place(ui, q, t);
        });
        let mut parts: Vec<usize> = all.iter().filter(|x| x.0 == t).map(|x| talk.part_of(x.1)).collect();
        parts.dedup();
        ui.indent(("way", at, t), |ui| {
            let mut said: Vec<&str> = vec![];
            for p in parts.iter().take(3).copied() {
                let part = &talk.parts[p];
                let mut picks: Vec<&(usize, usize, bool)> = all.iter().filter(|x| x.0 == t && talk.part_of(x.1) == p && !said.contains(&talk.choices[x.1].say.as_str())).collect();
                picks.dedup_by_key(|x| &talk.choices[x.1].say);
                if picks.is_empty() {
                    continue;
                }
                match part.scene.last() {
                    Some(line) => self.said(ui, db, q, line, 160),
                    None if !part.from.is_empty() => {
                        ui.label(RichText::new(format!("After you say \"{}\"", short(&part.from[part.from.len() - 1], 90))).color(DIM));
                    }
                    None => {}
                }
                ui.label(RichText::new(if picks.len() > 1 { "Answer with any of these:" } else { "Answer:" }).size(12.5).color(DIM));
                for x in picks.iter().take(4) {
                    let c = &talk.choices[x.1];
                    said.push(&c.say);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        ui.label("•");
                        ui.label(RichText::new(&c.say).color(Color32::WHITE));
                        if let Some(roll) = &c.roll {
                            ui.label(RichText::new(format!("{} {}", if x.2 { "pass" } else { "fail" }, check(roll))).size(12.5).color(GOLD));
                        }
                        if !c.only.is_empty() {
                            ui.label(RichText::new(format!("only for {}", c.only.join(", "))).size(12.5).color(DIM));
                        }
                        approval(ui, if x.2 { &c.good } else { &c.bad });
                    });
                }
                if picks.len() > 4 {
                    ui.label(RichText::new(format!("and {} more, see the whole conversation", picks.len() - 4)).size(12.5).color(DIM));
                }
                ui.add_space(4.0);
            }
        });
    }

    /// The conversations that lead to a step, and what to say in them.
    fn ways(&mut self, ui: &mut Ui, db: &Db, q: &Quests, at: (usize, usize)) {
        let all = q.paths.get(&at).map_or(&[][..], |v| v);
        let s = &q.quests[at.0].steps[at.1];
        if all.is_empty() {
            if !s.causes.is_empty() {
                let text = format!("Happens when: {}", s.causes.iter().take(3).cloned().collect::<Vec<_>>().join("; "));
                ui.horizontal_wrapped(|ui| self.rich(ui, db, q, &text, Some(at.0), |t| t.size(12.5).color(DIM)));
            }
            return;
        }
        let mut talks: Vec<usize> = all.iter().map(|x| x.0).collect();
        talks.dedup();
        if let Some(t) = talks.first() {
            self.way(ui, db, q, at, *t);
        }
        // the others say the same with different hats on
        if let Some(more) = talks.get(1..talks.len().min(3)).filter(|m| !m.is_empty()) {
            let name = if more.len() == 1 { "Or in another conversation".to_string() } else { format!("Or in {} other conversations", more.len()) };
            egui::CollapsingHeader::new(RichText::new(name).size(12.5).color(DIM)).id_salt(("more ways", at)).show(ui, |ui| {
                for t in more {
                    self.way(ui, db, q, at, *t);
                }
            });
        }
        if talks.len() > 3 {
            ui.label(RichText::new(format!("and {} other conversations, listed under Conversations", talks.len() - 3)).size(12.5).color(DIM));
        }
    }

    pub fn step(&mut self, ui: &mut Ui, db: &Db, q: &Quests, at: (usize, usize), best: bool) {
        let s = &q.quests[at.0].steps[at.1];
        ui.add_space(4.0);
        let row = ui.horizontal_wrapped(|ui| {
            if best {
                ui.label(RichText::new("Best").strong().color(GOOD));
            }
            let color = if best { Color32::WHITE } else { Color32::from_gray(212) };
            let hit = self.sought(&s.text);
            let label = self.rich(ui, db, q, if s.text.is_empty() { &s.note } else { &s.text }, Some(at.0), |t| lit(t.color(color), hit));
            if let Some(l) = label.filter(|_| hit) {
                self.found_line(&l);
            }
            ui.add_space(8.0);
            if s.xp.is_some() {
                ui.label(RichText::new(paid(s.xp)).size(12.5).color(GOLD));
            }
        });
        if !s.note.is_empty() {
            row.response.on_hover_text(&s.note);
        }
        ui.indent(("step", at), |ui| {
            self.rewards(ui, db, &s.rewards);
            self.ways(ui, db, q, at);
        });
    }

    /// What an answer leads to. `number` gives the shown number of a part.
    fn outcome(&mut self, ui: &mut Ui, db: &Db, q: &Quests, o: &Outcome, number: &dyn Fn(usize) -> Option<usize>) {
        for line in &o.replies {
            self.said(ui, db, q, line, usize::MAX);
        }
        if !o.approval.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Approval").size(12.5).color(DIM));
                approval(ui, o);
            });
        }
        for (a, b) in &o.steps {
            let x = &q.quests[*a];
            let s = &x.steps[*b];
            let text = if s.text.is_empty() { &s.note } else { &s.text };
            if text.is_empty() {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                if x.title.is_empty() || x.id.starts_with("HIDDEN") {
                    ui.label(RichText::new("Bonus XP").size(12.5).color(GOLD));
                } else {
                    ui.label(RichText::new(if s.closes { "Ends quest" } else { "Quest" }).size(12.5).color(DIM));
                    if ui.link(RichText::new(&x.title).size(12.5)).clicked() {
                        self.visit(Tab::Quests, |o| (o.view, o.quest) = (View::Quests, Some(x.id.clone())));
                    }
                }
                self.rich(ui, db, q, text, Some(*a), |t| t.size(12.5));
            });
        }
        match o.next {
            Some(n) => {
                if let Some(n) = number(n) {
                    ui.label(RichText::new(format!("Goes on to part {n}")).size(12.5).color(DIM));
                }
            }
            None => {
                ui.label(RichText::new("The conversation ends here").size(12.5).color(DIM));
            }
        }
    }

    fn talk_page(&mut self, ui: &mut Ui, db: &Db, q: &Quests) {
        let n = self.open.talk;
        let Some(t) = q.talks.get(n) else { return };
        ui.add_space(8.0);
        ui.label(RichText::new(&t.title).size(24.0).strong());
        ui.horizontal(|ui| {
            if !t.act.is_empty() {
                ui.label(RichText::new(t.act).color(DIM));
            }
            self.talk_place(ui, q, n);
        });
        ui.checkbox(&mut self.every_answer, "Show every answer, also the ones that change nothing");
        self.sound_bar(ui);

        // what was searched for is shown even when it changes nothing
        let seek = self.seek.as_ref().map(|s| s.0.clone()).unwrap_or_default();
        let sought = |c: &quests::Choice| !seek.is_empty() && (format!("You: {}", c.say) == seek || c.good.replies.iter().chain(&c.bad.replies).any(|s| s.shown() == seek));
        let part_sought = |p: &quests::Part| !seek.is_empty() && (p.scene.iter().any(|s| s.shown() == seek) || t.choices[p.first..p.first + p.len].iter().any(sought));
        let mut who: Vec<usize> = q.people.iter().enumerate().filter(|(_, p)| p.talks.contains(&n)).map(|x| x.0).collect();
        who.sort_by_key(|x| (q.people[*x].companion, std::cmp::Reverse(q.people[*x].lines)));
        who.truncate(8);
        if !who.is_empty() {
            ui.add_space(6.0);
            self.people_row(ui, q, &who);
        }
        let matters = |p: &quests::Part| t.choices[p.first..p.first + p.len].iter().any(|c| c.good.matters() || c.bad.matters());
        let shown: Vec<usize> = (0..t.parts.len()).filter(|p| t.parts[*p].len > 0 && (self.every_answer || matters(&t.parts[*p]) || part_sought(&t.parts[*p]))).collect();
        let number = |p: usize| shown.iter().position(|x| *x == p).map(|x| x + 1);
        let mut flow = self.flow(ui, db, 440.0, 3);
        for p in &shown {
            let part = &t.parts[*p];
            let all = &t.choices[part.first..part.first + part.len];
            let top = all.iter().map(|c| c.good.liked()).max().unwrap_or(0);
            flow.part(ui, |ui| {
                ui.add_space(14.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Part {}", number(*p).unwrap_or(0))).strong().size(15.0).color(GOLD));
                    let lines: Vec<_> = part.scene.iter().map(|s| s.line.clone()).collect();
                    if let Some(v) = self.voice.as_ref().filter(|v| lines.iter().filter(|l| v.has.contains(&l.0)).count() > 1)
                        && sound_button(ui, false, "Play all").clicked()
                    {
                        v.play(lines);
                    }
                });
                if !part.from.is_empty() {
                    let way: Vec<String> = part.from.iter().rev().take(3).rev().map(|f| format!("\"{}\"", short(f, 70))).collect();
                    let more = if part.from.len() > 3 { "... then " } else { "" };
                    ui.label(RichText::new(format!("You get here by saying {more}{}", way.join(", then "))).size(12.5).color(DIM));
                }
                for line in &part.scene {
                    self.said(ui, db, q, line, usize::MAX);
                }
                ui.add_space(4.0);
                for (i, c) in all.iter().enumerate() {
                    let big = c.good.matters() || c.bad.matters();
                    if !big && !self.every_answer && !sought(c) {
                        continue;
                    }
                    ui.indent(("choice", part.first + i), |ui| {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("You:").strong().color(Color32::from_rgb(140, 190, 240)));
                            let hit = self.seek.as_ref().is_some_and(|x| x.0 == format!("You: {}", c.say));
                            let say = RichText::new(&c.say).strong().color(Color32::WHITE);
                            let label = ui.label(if hit { say.background_color(FOUND) } else { say });
                            if hit {
                                self.found_line(&label);
                            }
                            if let Some(r) = &c.roll {
                                ui.label(RichText::new(check(r)).size(12.5).color(GOLD));
                            }
                            if !c.only.is_empty() {
                                ui.label(RichText::new(format!("only for {}", c.only.join(", "))).size(12.5).color(DIM));
                            }
                            if all.len() > 1 && top > 0 && c.good.liked() == top {
                                ui.label(RichText::new("most approval").size(12.5).color(GOOD));
                            }
                        });
                        if !c.needs.is_empty() {
                            ui.label(RichText::new(format!("Only shows up if: {}", c.needs.join("; "))).size(12.5).color(DIM));
                        }
                        if c.roll.is_some() {
                            ui.label(RichText::new("If you pass").size(12.5).color(GOOD));
                            ui.indent("pass", |ui| self.outcome(ui, db, q, &c.good, &number));
                            ui.label(RichText::new("If you fail").size(12.5).color(BAD));
                            ui.indent("fail", |ui| self.outcome(ui, db, q, &c.bad, &number));
                        } else {
                            self.outcome(ui, db, q, &c.good, &number);
                        }
                    });
                }
                let hidden = all.iter().filter(|c| !c.good.matters() && !c.bad.matters()).count();
                if hidden > 0 && !self.every_answer {
                    ui.label(RichText::new(format!("{hidden} other {} nothing", if hidden == 1 { "answer changes" } else { "answers change" })).size(12.5).color(DIM));
                }
            });
        }
        flow.finish(ui);
        ui.add_space(12.0);
        ui.label(RichText::new("Replies can differ with your race, class and what you did before. This shows the usual ones").size(12.5).color(DIM));
        Self::id_line(ui, &t.id);
    }

    fn puzzle_page(&mut self, ui: &mut Ui, db: &Db, q: &Quests) {
        let Some(x) = PUZZLES.get(self.open.puzzle) else { return };
        self.title(ui, db, x.name, "", Color32::WHITE, &format!("{}, {}", x.area, x.act));
        ui.set_max_width(ui.available_width().min(860.0));
        ui.horizontal(|ui| {
            let map = db.places.as_ref().and_then(|p| p.maps.iter().position(|m| m.name == x.map && m.act == x.act && m.sheet.holds(x.at.0 as f32, x.at.1 as f32)));
            if let Some(m) = map
                && ui.add(egui::Button::new("Show on map").min_size(vec2(110.0, 28.0))).clicked()
            {
                self.visit(Tab::Maps, |o| (o.map, o.spot) = (m, Some(x.at)));
            }
        });
        heading(ui, "What it opens");
        self.puzzle_line(ui, db, q, x.gives);
        heading(ui, "Answer");
        for (n, s) in x.steps.iter().enumerate() {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(format!("{}.", n + 1)).strong().color(GOLD));
                ui.vertical(|ui| self.puzzle_line(ui, db, q, s));
            });
            ui.add_space(3.0);
        }
        if !x.note.is_empty() {
            heading(ui, "Good to know");
            self.puzzle_line(ui, db, q, x.note);
        }
    }

    fn puzzle_line(&mut self, ui: &mut Ui, db: &Db, q: &Quests, text: &str) {
        let hit = self.sought(text);
        ui.horizontal_wrapped(|ui| {
            let l = self.rich(ui, db, q, text, None, |t| lit(t.size(15.0), hit));
            if let Some(l) = l.filter(|_| hit) {
                self.found_line(&l);
            }
        });
    }

    fn missable_page(&mut self, ui: &mut Ui, db: &Db, q: &Quests) {
        let areas = q.areas();
        let Some((act, area)) = areas.get(self.open.area) else { return };
        self.title(ui, db, if area.is_empty() { "Elsewhere" } else { area }, "", Color32::WHITE, if act.is_empty() { SEVERAL } else { act });
        let timers: Vec<_> = advice::TIMERS.iter().filter(|t| region(t.0) == (area.as_str(), *act)).collect();
        let mut flow = self.flow(ui, db, 420.0, 3);
        if !timers.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "On a timer");
                for (_, quest, t, checked) in timers {
                    ui.horizontal_wrapped(|ui| {
                        let hit = self.sought(t);
                        let l = ui.label(lit(RichText::new(format!("• {t}")), hit));
                        if hit {
                            self.found_line(&l);
                        }
                        if !checked {
                            ui.label(RichText::new(advice::WIKI).size(12.5).color(DIM));
                        }
                        if let Some(x) = q.quest(quest).map(|i| &q.quests[i])
                            && ui.link(RichText::new(&x.title).size(12.5)).clicked()
                        {
                            self.visit(Tab::Quests, |o| (o.view, o.quest) = (View::Quests, Some(x.id.clone())));
                        }
                    });
                }
            });
        }
        let extras: Vec<_> = q.extras.iter().filter(|e| e.act == *act && e.region == *area).collect();
        for (n, e) in extras.into_iter().enumerate() {
            flow.part(ui, |ui| {
                if n == 0 {
                    heading(ui, "Never in your journal");
                    ui.label(RichText::new("The game pays for these without saying so. The wording is mostly the developers' own notes").size(12.5).color(DIM));
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let hit = self.sought(&e.text);
                    let l = ui.label(lit(RichText::new(&e.text).strong(), hit));
                    if hit {
                        self.found_line(&l);
                    }
                    if e.xp.is_some() {
                        ui.label(RichText::new(paid(e.xp)).size(12.5).color(GOLD));
                    }
                });
                let s = &q.quests[e.at.0].steps[e.at.1];
                if e.rewards.is_empty() && s.causes.is_empty() && !q.paths.contains_key(&e.at) {
                    return;
                }
                ui.indent(("extra", e.at), |ui| {
                    self.rewards(ui, db, &e.rewards);
                    self.ways(ui, db, q, e.at);
                });
            });
        }
        flow.finish(ui);
    }
}

/// Marks a text when it's what was searched for.
pub fn lit(t: RichText, hit: bool) -> RichText {
    if hit { t.background_color(FOUND) } else { t }
}

pub fn minmax_name(b: &Build) -> String {
    let mut v: Vec<(&str, u32)> = vec![];
    for (class, _, n) in b.steps {
        match v.iter_mut().find(|x| x.0 == *class) {
            Some(x) => x.1 += n,
            None => v.push((class, *n)),
        }
    }
    v.iter().map(|(c, n)| format!("{c} {n}")).collect::<Vec<_>>().join(" / ")
}

pub fn source(p: &Place) -> String {
    match p.how {
        How::World => "• Lying in the world".into(),
        How::Inside => format!("• Inside {}", p.who),
        How::Sold => format!("• Sold by {}", p.who),
        How::Carried => format!("• Carried by {}", p.who),
        How::Worn => format!("• Worn by {}", p.who),
        How::Quest => format!("• Quest reward: {}", p.who),
        How::Crafted => format!("• Made from {}", p.who),
        How::Script if p.who.is_empty() => "• Given to you by the story".into(),
        How::Script => format!("• Given by a quest script: {}", p.who),
        How::Table => format!("• In the loot table {}", p.who),
    }
}

/// What a lock needs: the dice, or a key and who has it.
fn locked(ui: &mut Ui, p: &Places, l: &Lock, show: &std::cell::Cell<Option<(u16, (i32, i32))>>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.add_space(12.0);
        ui.label(RichText::new("Locked:").color(GOLD));
        ui.label(match l.dc {
            Some(dc) => format!("Sleight of Hand {dc}"),
            None => "can't be picked".into(),
        });
        for (name, at) in l.keys.iter().take(4) {
            let k = &p.places[*at as usize];
            ui.label(RichText::new("or").color(DIM));
            ui.label(RichText::new(name).strong());
            let how = match k.how {
                How::World => "lying in".to_string(),
                How::Inside => format!("in {},", k.who),
                _ => format!("on {},", k.who),
            };
            ui.label(how);
            match k.map.zip(k.at) {
                Some(x) => {
                    if ui.link(RichText::new(spot(k)).color(DIM)).on_hover_text("Show on the map").clicked() {
                        show.set(Some(x));
                    }
                }
                None => {
                    ui.label(RichText::new(spot(k)).color(DIM));
                }
            }
        }
    });
}

/// "Emerald Grove, Act 1 (X -410, Y 598)"
fn spot(p: &Place) -> String {
    let mut parts: Vec<String> = [p.area.as_str(), p.act].into_iter().filter(|s| !s.is_empty()).map(String::from).collect();
    // where someone who follows the story is parked at first says little
    if p.roams {
        parts.push("moves with the story, this is where they start".into());
    }
    let mut s = parts.join(", ");
    if let Some((x, y)) = p.at.filter(|_| !p.roams) {
        s += &format!(" (X {x}, Y {y})");
    }
    if p.how == How::Table {
        s += if s.is_empty() { "owner not in the files" } else { ", owner not in the files" };
    } else if p.event && !p.roams && matches!(p.how, How::World | How::Inside) {
        s += ", appears or moves during a quest";
    } else if p.event && p.how == How::Sold && p.at.is_none() {
        s += ", stock set by a quest";
    }
    s
}

/// Everything the search box should find an item by. Random loot is left out.
fn sources(p: &Places, id: &str) -> String {
    p.sure(id).take(200).map(|x| format!("{} {}\n", x.who, x.area)).collect()
}

pub fn kind_of(i: &Item) -> Kind {
    match i.kind {
        "Weapon" => Kind::Weapons,
        "Armor" => Kind::Worn,
        _ => Kind::Other,
    }
}

fn facts(i: &Item) -> Vec<(&'static str, String)> {
    let mut v = vec![];
    if let Some(w) = &i.weapon {
        let plus = if w.enchantment != 0 { format!("{:+}", w.enchantment) } else { String::new() };
        v.push(("Damage", format!("{}{plus} {}", w.damage, w.damage_type)));
        if !w.versatile.is_empty() {
            v.push(("Two-handed", format!("{}{plus} {}", w.versatile, w.damage_type)));
        }
        v.push(("Extra damage", w.extra.iter().map(|(d, t)| format!("{d} {t}")).collect::<Vec<_>>().join(", ")));
        v.push(("Range", if w.range > 0.0 { format!("{} m", w.range) } else { String::new() }));
    }
    v.push(("Armour class", i.ac.clone()));
    v.push(("Properties", i.properties.join(", ")));
    v.push(("Proficiency", i.proficiency.join(", ")));
    v.push(("Weight", if i.weight > 0.0 { format!("{} kg", i.weight) } else { String::new() }));
    v.retain(|x| !x.1.is_empty());
    v
}

pub fn spell_rows(ui: &mut Ui, s: &Spell) {
    row(ui, "Cost", &s.cost);
    row(ui, "Cooldown", &s.cooldown);
    row(ui, "Damage", &s.damage.join(", "));
    row(ui, "Roll", &s.roll);
    row(ui, "On a save", &s.on_save);
    row(ui, "Range", &s.range);
    row(ui, "Area", &s.area);
    row(ui, "Concentration", if s.concentration { "Yes" } else { "" });
    row(ui, "Ritual", if s.ritual { "Yes" } else { "" });
    row(ui, "Components", &s.parts);
}

fn creature_rows(ui: &mut Ui, c: &Creature) {
    row(ui, "Level", &c.level);
    ui.label(RichText::new("Armour value in the files").color(DIM)).on_hover_text("Before Dexterity and equipment, so the AC you see in game can be higher");
    ui.label(if c.armor_type.is_empty() { c.armor.clone() } else { format!("{} ({})", c.armor, c.armor_type) });
    ui.end_row();
    row(ui, "Per turn", &text::cost(&c.resources));
    row(ui, "Immune to", &c.immunities.join(", "));
}
