//! The list on the left and the page on the right, for every tab.

use eframe::egui::{self, Color32, RichText, Ui, vec2};

use crate::calc::{self, Edge};
use crate::db::{Class, Creature, Db, Item, Level, Rarity, Rules, Spell};
use crate::places::{Find, How, Place, Places};
use crate::{App, DIM, GOLD, GOOD, Kind, Sort, Tab, search, text};

const ICON: f32 = 28.0;
const ABILITIES: [&str; 6] = ["STR", "DEX", "CON", "INT", "WIS", "CHA"];

fn rarity_color(r: Rarity) -> Color32 {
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

fn heading(ui: &mut Ui, s: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(s).strong().size(15.0).color(GOLD));
}

fn row(ui: &mut Ui, name: &str, value: &str) {
    if !value.is_empty() {
        ui.label(RichText::new(name).color(DIM));
        // a grid cell doesn't wrap by itself
        if value.len() > 80 {
            ui.vertical(|ui| {
                ui.set_width(600.0);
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

fn modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

impl App {
    fn icon(&self, ui: &mut Ui, db: &Db, key: &str, size: f32) {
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
        if self.f.tab != Tab::Compare {
            egui::Panel::left("list").default_size(330.0).size_range(260.0..=460.0).show(ui, |ui| self.list(ui, db, r));
        }
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both().id_salt((self.f.tab as u8, &self.open.item, &self.open.spell)).auto_shrink(false).show(ui, |ui| {
                // long text wraps at a readable width
                ui.set_max_width(ui.available_width().min(if self.f.tab == Tab::Compare { f32::INFINITY } else { 860.0 }));
                match self.f.tab {
                    Tab::Items => self.item_page(ui, db, r),
                    Tab::Spells => self.spell_page(ui, db, r),
                    Tab::Classes => self.class_page(ui, db, r),
                    Tab::Feats => self.feat_page(ui, db, r),
                    Tab::Creatures => self.creature_page(ui, db, r),
                    Tab::Compare => self.compare_page(ui, db, r),
                }
                ui.add_space(24.0);
            });
        });
    }

    // ------------------------------------------------------------- lists

    fn filters(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut self.f.query).hint_text(if self.f.tab == Tab::Items { "Search names, effects, traders, areas" } else { "Search names and effects" }).desired_width(f32::INFINITY));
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
                    for (k, name) in [(Kind::Weapons, "Weapons"), (Kind::Worn, "Armour + jewellery"), (Kind::Other, "Other")] {
                        if ui.selectable_label(self.f.kind == k, name).clicked() {
                            self.f.kind = k;
                            self.f.group.clear();
                        }
                    }
                });
                ui.horizontal(|ui| {
                    let kind = self.f.kind;
                    let groups = r.items.iter().filter(|i| kind_of(i) == kind).map(|i| i.group.clone()).collect();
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
            Tab::Creatures => {
                ui.checkbox(&mut self.f.unnamed, "Also ones with only an internal name").on_hover_text("Some bosses get their name from the level they're placed in, which this app doesn't read yet");
            }
            _ => {}
        }
    }

    fn make_rows(&mut self, db: &Db, r: &Rules) {
        if self.made.as_ref() == Some(&self.f) {
            return;
        }
        let f = &self.f;
        let q = f.query.trim().to_lowercase();
        // names first, then things whose effect mentions it
        let score = |name: &str, id: &str, texts: &dyn Fn() -> String| match search::score(&f.query, name, id) {
            Some(s) => Some(s),
            None if q.len() >= 3 && texts().to_lowercase().contains(&q) => Some(20),
            None => None,
        };
        let effect = |passives: &[String]| {
            passives.iter().filter_map(|p| db.passive(r, p)).map(|p| format!("{} {}\n", p.name, p.text)).collect::<String>()
        };
        let mut v: Vec<(u32, usize)> = match f.tab {
            Tab::Items => r
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| kind_of(i) == f.kind && (f.group.is_empty() || i.group == f.group) && f.rarity.is_none_or(|x| x == i.rarity) && (f.spare || !i.spare))
                .filter(|(_, i)| f.act.is_empty() || db.places.as_ref().is_some_and(|p| p.sure(&i.id).any(|x| x.act == f.act)))
                .filter_map(|(n, i)| Some((score(&i.name, &i.id, &|| format!("{}\n{}\n{}", i.boosts.join("\n"), effect(&i.passives), db.places.as_ref().map_or(String::new(), |p| sources(p, &i.id))))?, n)))
                .collect(),
            Tab::Spells => r
                .spells
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    (f.all_spells || !s.classes.is_empty())
                        && f.level.is_none_or(|l| l == s.level && !s.school.is_empty())
                        && (f.class.is_empty() || s.classes.iter().any(|c| c.0 == f.class || c.0.starts_with(&format!("{} (", f.class))))
                        && (f.school.is_empty() || s.school == f.school)
                        && (!f.concentration || s.concentration)
                        && (!f.ritual || s.ritual)
                })
                .filter_map(|(n, s)| Some((score(&s.name, &s.id, &|| s.text.clone())?, n)))
                .collect(),
            Tab::Classes => db
                .classes
                .iter()
                .enumerate()
                .filter_map(|(n, c)| Some((score(&c.name, "", &|| c.subclasses.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(" "))?, n)))
                .collect(),
            Tab::Feats => db.feats.iter().enumerate().filter_map(|(n, x)| Some((score(&x.name, "", &|| x.text.clone())?, n))).collect(),
            Tab::Creatures => r
                .creatures
                .iter()
                .enumerate()
                .filter(|(_, c)| f.unnamed || !c.unnamed)
                .filter_map(|(n, c)| Some((score(&c.name, &c.id, &String::new)?, n)))
                .collect(),
            Tab::Compare => vec![],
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
        self.rows = v.into_iter().map(|x| x.1).collect();
        self.made = Some(self.f.clone());
    }

    fn list(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        self.filters(ui, db, r);
        self.make_rows(db, r);
        ui.label(RichText::new(format!("{} shown", self.rows.len())).color(DIM).small());
        ui.separator();
        let mut pick = None;
        egui::ScrollArea::vertical().id_salt(("rows", self.f.tab as u8)).auto_shrink(false).show_rows(ui, ICON + 6.0, self.rows.len(), |ui, range| {
            for n in &self.rows[range] {
                let n = *n;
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
                    _ => {
                        let c = &r.creatures[n];
                        let on = self.open.creature.as_ref().is_some_and(|o| o.0 == c.id && o.1 == c.name);
                        (c.name.as_str(), c.icon.as_str(), format!("{} HP", c.hp), Color32::from_gray(225), on)
                    }
                };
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
                        ui.add(egui::Label::new(RichText::new(name).color(color)).truncate().selectable(false));
                    });
                });
                let id = match self.f.tab {
                    Tab::Items => r.items[n].id.as_str(),
                    Tab::Spells => r.spells[n].id.as_str(),
                    Tab::Creatures => r.creatures[n].id.as_str(),
                    _ => "",
                };
                if !id.is_empty() {
                    hit.clone().on_hover_text(id);
                }
                if hit.clicked() {
                    pick = Some(n);
                }
            }
        });
        if let Some(n) = pick {
            match self.f.tab {
                Tab::Items => self.open.item = Some(r.items[n].id.clone()),
                Tab::Spells => self.open.spell = Some(r.spells[n].id.clone()),
                Tab::Classes => (self.open.class, self.open.subclass) = (n, None),
                Tab::Feats => self.open.feat = n,
                Tab::Creatures => self.open.creature = Some((r.creatures[n].id.clone(), r.creatures[n].name.clone())),
                Tab::Compare => {}
            }
        }
    }

    // ------------------------------------------------------- shared parts

    fn title(&self, ui: &mut Ui, db: &Db, name: &str, icon: &str, color: Color32, under: &str) {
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

    fn id_line(ui: &mut Ui, id: &str) {
        ui.add_space(12.0);
        ui.label(RichText::new(format!("Internal name: {id}")).small().color(DIM));
    }

    fn nothing(ui: &mut Ui, what: &str) {
        ui.add_space(60.0);
        ui.vertical_centered(|ui| ui.label(RichText::new(format!("Pick {what} from the list")).color(DIM)));
    }

    // ------------------------------------------------------------- pages

    fn item_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let Some(i) = self.open.item.as_ref().and_then(|id| r.item_at.get(id)).map(|i| &r.items[*i]) else { return Self::nothing(ui, "an item") };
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
        egui::Grid::new("item").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
            for (name, value) in facts(i) {
                row(ui, name, &value);
            }
        });
        if !i.boosts.is_empty() {
            heading(ui, "Bonuses");
            for b in &i.boosts {
                ui.label(format!("• {b}"));
            }
        }
        if i.passives.iter().any(|p| db.passive(r, p).is_some()) {
            heading(ui, "Effects");
            self.passives(ui, db, r, &i.passives);
        }
        let statuses: Vec<_> = i.statuses.iter().filter_map(|s| db.status(r, s)).collect();
        if !statuses.is_empty() {
            heading(ui, "While equipped");
            for s in statuses {
                ui.label(RichText::new(&s.name).strong());
                ui.label(&s.text);
            }
        }
        if i.spells.iter().any(|s| r.spell_at.contains_key(s)) {
            heading(ui, "Gives");
            self.spell_links(ui, db, r, &i.spells);
        }
        self.where_to(ui, db, i);
        if i.weapon.is_some() {
            self.calculator(ui, i);
        }
        if !i.text.is_empty() {
            heading(ui, "Description");
            ui.label(RichText::new(&i.text).italics());
        }
        self.honour_box(ui, db, i.kind, &i.id);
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
        let lines = |ui: &mut Ui, v: &[Find]| {
            for f in v {
                let place = &p.places[f.place as usize];
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(source(place));
                    ui.label(RichText::new(spot(place)).color(DIM));
                    if let Some(c) = f.chance.filter(|c| *c <= 0.999) {
                        let c = c * 100.0;
                        ui.label(RichText::new(if c < 1.0 { "under 1%".to_string() } else { format!("{c:.0}%") }).color(GOLD));
                    }
                    if f.from_level > 1 {
                        ui.label(RichText::new(format!("from level {}", f.from_level)).color(DIM));
                    }
                });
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
    }

    fn calculator(&mut self, ui: &mut Ui, i: &Item) {
        let Some(w) = &i.weapon else { return };
        let a = &mut self.attack;
        heading(ui, "Hit chance and damage");
        egui::Grid::new("fields").num_columns(8).spacing([12.0, 6.0]).show(ui, |ui| {
            let mut n = 0;
            let mut field = |name: &str, v: &mut i32, range: std::ops::RangeInclusive<i32>, hint: &str| {
                ui.label(RichText::new(name).color(DIM));
                ui.add(egui::DragValue::new(v).range(range)).on_hover_text(hint);
                n += 1;
                if n == 4 {
                    ui.end_row();
                }
            };
            let ability = if w.finesse { "STR/DEX modifier" } else if w.ranged { "DEX modifier" } else { "STR modifier" };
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
        let Some(s) = self.open.spell.as_ref().and_then(|id| r.spell_at.get(id)).map(|i| &r.spells[*i]) else { return Self::nothing(ui, "a spell") };
        let under = if s.school.is_empty() { "Action or ability".to_string() } else { format!("{} · {}", level_name(s.level), s.school) };
        self.title(ui, db, &s.name, &s.icon, Color32::WHITE, &under);
        if !s.text.is_empty() {
            ui.label(&s.text);
            ui.add_space(8.0);
        }
        egui::Grid::new("spell").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| spell_rows(ui, s));
        if !s.upcast.is_empty() {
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
        }
        if !s.versions.is_empty() {
            heading(ui, "Versions");
            self.spell_links(ui, db, r, &s.versions);
        }
        if !s.classes.is_empty() {
            heading(ui, "Who can learn it");
            for (class, level) in &s.classes {
                ui.label(format!("• {class}, from class level {level}"));
            }
        }
        let givers: Vec<&Item> = r.items.iter().filter(|i| !i.spare && i.spells.contains(&s.id)).take(40).collect();
        if !givers.is_empty() {
            heading(ui, "Items that give it");
            for i in givers {
                ui.horizontal(|ui| {
                    self.icon(ui, db, &i.icon, 24.0);
                    if ui.link(RichText::new(&i.name).color(rarity_color(i.rarity))).clicked() {
                        self.f.kind = kind_of(i);
                        self.visit(Tab::Items, |o| o.item = Some(i.id.clone()));
                    }
                });
            }
        }
        self.honour_box(ui, db, "SpellData", &s.id);
        Self::id_line(ui, &s.id);
    }

    fn class_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let Some(c) = db.classes.get(self.open.class) else { return Self::nothing(ui, "a class") };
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
        for level in 1..=12 {
            let rows: Vec<(&Class, &Level)> = [Some(c), sub].into_iter().flatten().flat_map(|x| x.levels.iter().filter(move |l| l.level == level).map(move |l| (x, l))).collect();
            if rows.is_empty() {
                continue;
            }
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
        }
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
        let Some(f) = db.feats.get(self.open.feat) else { return Self::nothing(ui, "a feat") };
        self.title(ui, db, &f.name, "", Color32::WHITE, "Feat");
        ui.label(&f.text);
        if f.passives.iter().any(|p| db.passive(r, p).is_some_and(|p| !p.text.is_empty())) {
            heading(ui, "Gives");
            self.passives(ui, db, r, &f.passives);
        }
        if !f.picks.is_empty() {
            heading(ui, "Choices");
            self.picks(ui, db, r, &f.picks, (0, 0));
        }
    }

    fn creature_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let find = |(id, name): &(String, String)| r.creatures.iter().find(|c| c.id == *id && c.name == *name);
        let Some(c) = self.open.creature.as_ref().and_then(find) else { return Self::nothing(ui, "a creature") };
        self.title(ui, db, &c.name, "", Color32::WHITE, if c.unnamed { "Internal name only" } else { "" });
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
        if !c.resistances.is_empty() {
            heading(ui, "Damage types");
            egui::Grid::new("resist").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
                for (t, v) in &c.resistances {
                    ui.label(t);
                    let color = if v.contains("Vulnerable") { GOOD } else if v.contains("Immune") { Color32::from_rgb(235, 130, 110) } else { Color32::from_rgb(230, 190, 110) };
                    ui.colored_label(color, v);
                    ui.end_row();
                }
            });
        }
        if !c.boosts.is_empty() {
            heading(ui, "Bonuses");
            for b in &c.boosts {
                ui.label(format!("• {b}"));
            }
        }
        if c.passives.iter().any(|p| db.passive(r, p).is_some()) {
            heading(ui, "Features");
            self.passives(ui, db, r, &c.passives);
        }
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
        self.honour_box(ui, db, "Character", &c.id);
        Self::id_line(ui, &c.id);
    }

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

fn source(p: &Place) -> String {
    match p.how {
        How::World => "• Lying in the world".into(),
        How::Inside => format!("• Inside {}", p.who),
        How::Sold => format!("• Sold by {}", p.who),
        How::Carried => format!("• Carried by {}", p.who),
        How::Worn => format!("• Worn by {}", p.who),
        How::Quest => format!("• Quest reward: {}", p.who),
        How::Crafted => format!("• Made from {}", p.who),
        How::Script => format!("• Given by a quest script: {}", p.who),
        How::Table => format!("• In the loot table {}", p.who),
    }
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

fn kind_of(i: &Item) -> Kind {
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

fn spell_rows(ui: &mut Ui, s: &Spell) {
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
