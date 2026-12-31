//! The Builds tab, laid out like levelling up in the game: pick a level, see
//! what to choose and what you get, and read what each thing does.

use std::rc::Rc;

use eframe::egui::{self, Align2, Color32, FontId, Key, Modifiers, RichText, Sense, Stroke, StrokeKind, Ui, vec2};

use crate::builds::{BUILDS, Build, item, plans};
use crate::db::{Class, Db, Rules, Spell};
use crate::flow::Flow;
use crate::pages::{ABILITIES, heading, minmax_name, modifier, rank, spell_rows};
use crate::{App, DIM, GOLD, GOOD, Tab};

const NAMES: [&str; 6] = ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"];
pub const EDGE: Color32 = Color32::from_rgb(120, 92, 48);

#[derive(Default, PartialEq, Clone, Copy)]
enum Part {
    #[default]
    Levels,
    Gear,
    Damage,
    Play,
}

pub struct Plan {
    part: Part,
    level: u32,
    /// which tile is explained
    picked: usize,
    build: usize,
    /// what each level has, for (build, honour mode)
    all: Option<(usize, bool, Rc<Vec<Vec<Gain>>>)>,
}

impl Default for Plan {
    fn default() -> Self {
        Plan { part: Part::Levels, level: 1, picked: 0, build: 0, all: None }
    }
}

/// Something chosen or gained at a level.
pub struct Gain {
    pub name: String,
    /// "Fighting style", "Feat"
    pub kind: String,
    pub icon: String,
    pub text: String,
    /// what to do with it
    pub how: String,
    pub choose: bool,
    pub spell: Option<String>,
    /// page with more about it
    pub key: Option<String>,
}

fn class_at<'a>(db: &'a Db, class: &str, sub: &str) -> Vec<&'a Class> {
    let c = db.classes.iter().find(|c| c.name == class);
    let s = c.and_then(|c| c.subclasses.iter().find(|s| s.name == sub));
    [c, s].into_iter().flatten().collect()
}

fn of_spell(s: &Spell, choose: bool) -> Gain {
    let kind = if s.school.is_empty() {
        "Action".to_string()
    } else if s.level == 0 {
        "Cantrip".into()
    } else {
        format!("Level {} spell", s.level)
    };
    Gain { name: s.name.clone(), kind, icon: s.icon.clone(), text: s.text.clone(), how: String::new(), choose, spell: Some(s.id.clone()), key: Some(format!("Spells/{}", s.id)) }
}

/// A spell or passive by its id.
fn by_id(db: &Db, r: &Rules, id: &str, choose: bool) -> Option<Gain> {
    if let Some(s) = r.spell_at.get(id).map(|i| &r.spells[*i]) {
        return Some(of_spell(s, choose));
    }
    db.passive(r, id).map(|p| Gain { name: p.name, kind: if choose { "Feature to pick".into() } else { "Feature".into() }, icon: p.icon, text: p.text, how: String::new(), choose, spell: None, key: None })
}

/// Everything a plan has at a character level, choices first.
pub fn gains(db: &Db, r: &Rules, b: &Build, level: u32) -> Vec<Gain> {
    let Some((class, sub, at)) = b.step(level) else { return vec![] };
    let mut out: Vec<Gain> = vec![];
    let own = class_at(db, class, sub);
    if at == 1 {
        out.push(Gain { name: class.into(), kind: "Class".into(), icon: String::new(), text: own.first().map(|c| c.text.clone()).unwrap_or_default(), how: String::new(), choose: true, spell: None, key: Some(format!("Classes/{class}")) });
    }
    if !sub.is_empty() && own.first().is_some_and(|c| c.levels.iter().any(|l| l.level == at && l.subclass)) {
        out.push(Gain { name: sub.into(), kind: "Subclass".into(), icon: String::new(), text: own.get(1).map(|c| c.text.clone()).unwrap_or_default(), how: String::new(), choose: true, spell: None, key: Some(format!("Classes/{class}/{sub}")) });
    }
    if let Some((_, feat, how)) = b.feats.iter().find(|f| f.0 == level) {
        let f = db.feats.iter().find(|f| f.name == *feat);
        let icon = f.and_then(|f| f.passives.iter().find_map(|p| db.passive(r, p))).map(|p| p.icon).unwrap_or_default();
        out.push(Gain { name: feat.to_string(), kind: "Feat".into(), icon, text: f.map(|f| f.text.clone()).unwrap_or_default(), how: how.to_string(), choose: true, spell: None, key: Some(format!("Feats/{feat}")) });
    }
    for name in b.picks.iter().filter(|p| p.0 == level).flat_map(|p| p.1) {
        // from the lists of this class first, then of the ones before it
        let found = (1..=level).rev().filter_map(|l| b.step(l)).find_map(|(class, sub, n)| {
            class_at(db, class, sub).into_iter().flat_map(|c| &c.levels).filter(|l| l.level <= n).find_map(|l| {
                l.picks
                    .iter()
                    .find_map(|(what, ids)| ids.iter().filter_map(|id| by_id(db, r, id, true)).find(|g| g.name == *name).map(|g| (what.clone(), g)))
                    .or_else(|| l.passives.iter().filter_map(|id| by_id(db, r, id, true)).find(|g| g.name == *name).map(|g| (String::new(), g)))
            })
        });
        if let Some((_, g)) = found {
            out.push(g);
        }
    }
    for l in own.iter().flat_map(|c| c.levels.iter().filter(|l| l.level == at)) {
        let spells = l.picks.iter().filter(|p| p.0 == "Learns").flat_map(|p| &p.1);
        for g in l.passives.iter().chain(spells).filter_map(|id| by_id(db, r, id, false)) {
            if !out.iter().any(|x| x.name == g.name) {
                out.push(g);
            }
        }
    }
    out
}

/// Ability scores once the feats up to a level are in.
// CHA 8 and still talking to people about this app
pub fn scores(b: &Build, level: u32) -> [i32; 6] {
    let mut s = b.scores;
    for part in b.feats.iter().filter(|f| f.0 <= level).flat_map(|f| f.2.split(", ")) {
        if let Some((name, n)) = part.split_once(" +")
            && let (Some(i), Ok(n)) = (NAMES.iter().position(|a| *a == name), n.parse::<i32>())
        {
            s[i] += n;
        }
    }
    s
}

/// Who else would like it. There's one, and there are ten of them. It's the
/// colony all over again.
fn sharing(b: &Build, name: &str) -> String {
    let who: Vec<&str> = BUILDS.iter().filter(|x| x.survivor() && x.who != b.who && x.gear.iter().flat_map(|g| g.1).any(|g| g.0 == name)).filter_map(|x| x.who.split(',').next()).collect();
    match &who[..] {
        [] => String::new(),
        [all @ ..] if all.len() > 4 => format!("{} other survivors want it too", all.len()),
        [one] => format!("{one} wants it too"),
        [most @ .., last] => format!("{} and {last} want it too", most.join(", ")),
    }
}

impl App {
    pub fn build_page(&mut self, ui: &mut Ui, db: &Db, r: &Rules) {
        let n = self.open.build.min(BUILDS.len() - 1);
        let b = &BUILDS[n];
        if self.plan.build != n {
            self.plan = Plan { build: n, part: self.plan.part, ..Plan::default() };
        }
        let honour = self.f.honour;
        self.title(ui, db, b.who, "", Color32::WHITE, &format!("{} · {}", b.title, minmax_name(b)));
        ui.label(b.pitch);
        if plans(b.who).count() > 1 {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (k, x) in plans(b.who) {
                    let name = if x.survivor() {
                        "Staying alive"
                    } else if x.balanced() {
                        "Balanced"
                    } else {
                        x.who.split_once(", ").map_or("Damage", |w| w.1)
                    };
                    let mut name = name.to_string();
                    name[..1].make_ascii_uppercase();
                    if ui.add(egui::Button::selectable(k == n, RichText::new(name).size(14.0)).min_size(vec2(96.0, 26.0))).on_hover_text(x.title).clicked() && k != n {
                        self.visit(Tab::Builds, |o| o.build = k);
                    }
                }
            });
        }
        ui.add_space(4.0);
        let on = self.floating();
        if ui.button(if on { "Close the window over the game" } else { "Show over the game" }).on_hover_text("A small window that stays on top while you play. Switches between Astarion and Lae'zel when you select them. The game has to be in Borderless or Windowed").clicked() {
            let ctx = ui.ctx().clone();
            self.float(&ctx, !on, (!on).then_some(n));
        }
        ui.add_space(8.0);
        // with room for three columns there's nothing left to hide behind tabs
        let mut flow = self.flow(ui, db, 400.0, 3);
        let whole = flow.columns >= 3;
        if !whole {
            ui.horizontal(|ui| {
                for (p, name) in [(Part::Levels, "Level up"), (Part::Gear, "Gear"), (Part::Damage, if b.survivor() || b.comfort() { "Toughness" } else { "Damage" }), (Part::Play, "How to play")] {
                    if ui.add(egui::Button::selectable(self.plan.part == p, RichText::new(name).size(15.0)).min_size(vec2(96.0, 28.0))).clicked() {
                        self.plan.part = p;
                    }
                }
            });
            ui.add_space(6.0);
            // the tabs came after the columns were measured, so measure again
            flow = Flow::new(ui, (n, self.plan.part as u8, db.places.is_some(), honour), 400.0, 2);
        }
        let open = |app: &App, p: Part| whole || app.plan.part == p;
        if open(self, Part::Levels) {
            if whole {
                flow.part(ui, |ui| self.level_up(ui, db, r, b));
            } else {
                self.level_up(ui, db, r, b);
                return;
            }
        }
        // what these pages are about goes first
        if (b.survivor() || b.balanced() || b.comfort()) && open(self, Part::Damage) {
            self.tough_part(ui, &mut flow, db, b);
        }
        if open(self, Part::Play) {
            flow.part(ui, |ui| {
                heading(ui, "How to play");
                for p in b.play {
                    ui.label(format!("• {p}"));
                    ui.add_space(3.0);
                }
            });
        }
        if open(self, Part::Gear) {
            for (n, (act, names)) in b.gear.iter().enumerate() {
                flow.part(ui, |ui| {
                    heading(ui, &format!("Gear in act {act}"));
                    for (name, why) in *names {
                        if let Some(i) = item(db, name) {
                            ui.horizontal(|ui| self.item_link(ui, db, i));
                            let mut line = why.to_string();
                            line[..1].make_ascii_uppercase();
                            ui.horizontal_top(|ui| {
                                ui.add_space(30.0);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(line).size(12.5).color(DIM));
                                    let also = if b.survivor() { sharing(b, name) } else { String::new() };
                                    if !also.is_empty() {
                                        ui.label(RichText::new(also).size(12.0).color(GOLD));
                                    }
                                });
                            });
                            ui.add_space(4.0);
                        }
                    }
                    if n + 1 == b.gear.len() {
                        ui.label(
                            RichText::new(if b.survivor() { "Point at an item to see what it does. There's one of most of these, so share them out: boots that can't slip go to whoever stands in front, the health amulet to the lowest Constitution" } else { "Point at an item to see what it does" })
                                .small()
                                .color(DIM),
                        );
                    }
                });
            }
        }
        if open(self, Part::Damage) && !b.survivor() && !b.balanced() && !b.comfort() {
            self.tough_part(ui, &mut flow, db, b);
        }
        if open(self, Part::Damage) && !b.survivor() && !b.comfort() {
            if self.ranks.as_ref().is_none_or(|k| k.build != n || k.ac != self.attack.ac) {
                self.ranks = Some(rank(db, db.places.as_ref(), n, self.attack.ac));
            }
            // taken out while links below change the app, put back after.
            // Indiana Jones and the bag of sand, but it's an Option
            if let Some(k) = self.ranks.take() {
                self.rank_tables(ui, &mut flow, db, b, &k);
                self.ranks = Some(k);
            }
        }
        flow.finish(ui);
    }

    fn level_up(&mut self, ui: &mut Ui, db: &Db, r: &Rules, b: &Build) {
        // left and right, unless someone's typing
        if ui.memory(|m| m.focused()).is_none() {
            let step = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight) as i32 - i.consume_key(Modifiers::NONE, Key::ArrowLeft) as i32);
            if step != 0 {
                (self.plan.level, self.plan.picked) = ((self.plan.level as i32 + step).clamp(1, 12) as u32, 0);
            }
        }
        let level = self.plan.level.clamp(1, 12);
        let honour = self.f.honour;
        let every = match &self.plan.all {
            Some((n, h, all)) if (*n, *h) == (self.plan.build, honour) => all.clone(),
            _ => {
                let all = Rc::new((1..=12).map(|l| gains(db, r, b, l)).collect::<Vec<_>>());
                self.plan.all = Some((self.plan.build, honour, all.clone()));
                all
            }
        };
        self.level_row(ui, b, &every, level);
        let Some((class, sub, at)) = b.step(level) else { return };
        let all = &every[level as usize - 1];

        egui::Frame::new().fill(Color32::from_rgb(24, 20, 19)).stroke(Stroke::new(1.0, EDGE)).corner_radius(6.0).inner_margin(14.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(format!("Level {level}")).size(24.0).strong().color(Color32::from_rgb(244, 222, 180)));
                let has_sub = !sub.is_empty() && class_at(db, class, "").first().is_some_and(|c| c.levels.iter().any(|l| l.subclass && l.level <= at));
                ui.label(RichText::new(if has_sub { format!("{class} {at} · {sub}") } else { format!("{class} {at}") }).size(14.0).color(GOLD));
            });
            line(ui);
            self.ability_row(ui, b, level);
            line(ui);

            let picked = self.plan.picked.min(all.len().saturating_sub(1));
            for (choose, name) in [(true, "Choose"), (false, "You get")] {
                let these: Vec<usize> = (0..all.len()).filter(|i| all[*i].choose == choose).collect();
                if these.is_empty() {
                    if choose {
                        ui.label(RichText::new("Nothing to choose at this level").color(DIM));
                    }
                    continue;
                }
                ui.label(RichText::new(name).size(15.0).strong().color(if choose { GOOD } else { GOLD }));
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for i in these {
                        if self.tile(ui, db, &all[i], i == picked) {
                            self.plan.picked = i;
                        }
                    }
                });
                ui.add_space(8.0);
            }
            if let Some(g) = all.get(picked) {
                line(ui);
                self.explain(ui, db, r, g);
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for (name, to) in [("← Previous level", level - 1), ("Next level →", level + 1)] {
                if ui.add_enabled((1..=12).contains(&to), egui::Button::new(RichText::new(name).size(14.0)).min_size(vec2(130.0, 30.0))).clicked() {
                    (self.plan.level, self.plan.picked) = (to, 0);
                }
            }
            ui.label(RichText::new("or the left and right keys").color(DIM));
        });
        ui.add_space(6.0);
        egui::CollapsingHeader::new("Every choice in one list").id_salt(("choices", b.who)).show(ui, |ui| {
            egui::Grid::new("choices").num_columns(3).striped(true).spacing([18.0, 5.0]).show(ui, |ui| {
                for l in 1..=12 {
                    let Some((class, _, at)) = b.step(l) else { continue };
                    ui.label(RichText::new(l.to_string()).strong().color(GOLD));
                    ui.label(format!("{class} {at}"));
                    ui.horizontal_wrapped(|ui| {
                        ui.set_width(ui.available_width().clamp(160.0, 700.0));
                        for (i, g) in every[l as usize - 1].iter().enumerate().filter(|x| x.1.choose) {
                            let how = if g.how.is_empty() { String::new() } else { format!(" ({})", g.how) };
                            if ui.link(RichText::new(format!("{}{how}", g.name)).color(GOOD)).on_hover_ui(|ui| tip(ui, g)).clicked() {
                                (self.plan.level, self.plan.picked) = (l, i);
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
        ui.label(RichText::new("Starting over? Ask Withers at your camp to respec companions into this").small().color(DIM));
    }

    /// The twelve levels. A green mark means there's something to choose.
    fn level_row(&mut self, ui: &mut Ui, b: &Build, every: &[Vec<Gain>], level: u32) {
        let gap = 4.0;
        let w = ((ui.available_width() - 11.0 * gap) / 12.0 - 0.5).min(66.0);
        let size = (w / 2.0 - 1.0).min(18.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for l in 1..=12 {
                let Some((class, _, _)) = b.step(l) else { continue };
                let (rect, hit) = ui.allocate_exact_size(vec2(w, 62.0), Sense::click());
                let on = l == level;
                let p = ui.painter();
                let c = rect.center_top() + vec2(0.0, 21.0);
                let ring = if on {
                    Color32::from_rgb(255, 214, 130)
                } else if hit.hovered() {
                    GOLD
                } else {
                    EDGE
                };
                p.circle(c, size, if on { Color32::from_rgb(96, 34, 34) } else { Color32::from_rgb(34, 28, 26) }, Stroke::new(if on { 2.5 } else { 1.5 }, ring));
                p.text(c, Align2::CENTER_CENTER, l, FontId::proportional(16.0), if on { Color32::WHITE } else { Color32::from_gray(200) });
                // twelve times Barbarian doesn't fit, and everyone got it the first time
                if w >= 50.0 || l == 1 || b.step(l - 1).is_none_or(|x| x.0 != class) {
                    let (at, side) = if w < 50.0 { (rect.left_bottom(), Align2::LEFT_BOTTOM) } else { (rect.center_bottom(), Align2::CENTER_BOTTOM) };
                    p.text(at, side, class, FontId::proportional((w / 4.6).clamp(8.5, 11.5)), if on { GOLD } else { DIM });
                }
                let choices: Vec<&str> = every[l as usize - 1].iter().filter(|g| g.choose).map(|g| g.name.as_str()).collect();
                if !choices.is_empty() {
                    p.circle_filled(c + vec2(13.0, -13.0), 4.5, GOOD);
                }
                let hint = if choices.is_empty() { "Nothing to choose".to_string() } else { format!("Choose: {}", choices.join(", ")) };
                if hit.on_hover_text(hint).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    (self.plan.level, self.plan.picked) = (l, 0);
                }
            }
        });
        ui.add_space(8.0);
    }

    fn ability_row(&self, ui: &mut Ui, b: &Build, level: u32) {
        let (now, before) = (scores(b, level), if level > 1 { scores(b, level - 1) } else { scores(b, level) });
        ui.horizontal(|ui| {
            let w = ((ui.available_width() - 5.0 * 8.0) / 6.0).min(82.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add_space(((ui.available_width() - 6.0 * w - 5.0 * 8.0) / 2.0).max(0.0));
            for i in 0..6 {
                let (rect, hit) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
                let up = now[i] > before[i];
                let p = ui.painter();
                p.rect(rect, 5.0, Color32::from_rgb(34, 28, 26), Stroke::new(1.0, if up { GOOD } else { EDGE }), StrokeKind::Inside);
                p.text(rect.center_top() + vec2(0.0, 5.0), Align2::CENTER_TOP, ABILITIES[i], FontId::proportional(11.5), DIM);
                p.text(rect.center() + vec2(0.0, 1.0), Align2::CENTER_CENTER, now[i], FontId::proportional(19.0), if up { GOOD } else { Color32::WHITE });
                p.text(rect.center_bottom() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, format!("{:+}", modifier(now[i])), FontId::proportional(11.5), GOLD);
                hit.on_hover_text(if up { format!("{} goes from {} to {}", NAMES[i], before[i], now[i]) } else { format!("{} {}", NAMES[i], now[i]) });
            }
        });
    }

    fn tile(&self, ui: &mut Ui, db: &Db, g: &Gain, on: bool) -> bool {
        let (rect, hit) = ui.allocate_exact_size(vec2(92.0, 100.0), Sense::click());
        let edge = if on {
            Color32::from_rgb(255, 214, 130)
        } else if g.choose {
            GOOD.gamma_multiply(0.7)
        } else {
            EDGE
        };
        let fill = if on {
            Color32::from_rgb(70, 44, 26)
        } else if hit.hovered() {
            Color32::from_rgb(52, 42, 36)
        } else {
            Color32::from_rgb(34, 28, 26)
        };
        ui.painter().rect(rect, 5.0, fill, Stroke::new(if on { 2.0 } else { 1.0 }, edge), StrokeKind::Inside);
        let pic = egui::Rect::from_center_size(rect.center_top() + vec2(0.0, 33.0), vec2(48.0, 48.0));
        if db.icons.contains_key(&g.icon) {
            let mut at = ui.new_child(egui::UiBuilder::new().max_rect(pic));
            self.icon(&mut at, db, &g.icon, 48.0);
        } else {
            // the game's files have no picture for it
            ui.painter().circle(pic.center(), 21.0, Color32::from_rgb(60, 30, 28), Stroke::new(1.0, EDGE));
            ui.painter().text(pic.center(), Align2::CENTER_CENTER, g.name.chars().next().unwrap_or(' '), FontId::proportional(22.0), Color32::from_rgb(244, 222, 180));
        }
        let mut job = egui::text::LayoutJob::simple(g.name.clone(), FontId::proportional(11.5), Color32::from_gray(228), 84.0);
        job.halign = egui::Align::Center;
        job.wrap.max_rows = 2;
        let text = ui.painter().layout_job(job);
        ui.painter().galley(egui::pos2(rect.center().x, rect.top() + 78.0 - text.size().y / 2.0), text, Color32::WHITE);
        hit.on_hover_ui(|ui| tip(ui, g)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    fn explain(&mut self, ui: &mut Ui, db: &Db, r: &Rules, g: &Gain) {
        ui.horizontal_top(|ui| {
            if db.icons.contains_key(&g.icon) {
                self.icon(ui, db, &g.icon, 56.0);
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(&g.name).size(18.0).strong());
                ui.label(RichText::new(&g.kind).color(DIM));
                if !g.how.is_empty() {
                    ui.label(RichText::new(&g.how).strong().color(GOOD));
                }
                if !g.text.is_empty() {
                    ui.label(&g.text);
                }
                if let Some(s) = g.spell.as_ref().and_then(|s| r.spell_at.get(s)).map(|i| &r.spells[*i]) {
                    ui.add_space(4.0);
                    egui::Grid::new("about").num_columns(2).spacing([20.0, 4.0]).show(ui, |ui| spell_rows(ui, s));
                }
                if let Some(k) = &g.key
                    && ui.link("Open its page").clicked()
                {
                    self.go(db, k);
                }
            });
        });
    }
}

fn tip(ui: &mut Ui, g: &Gain) {
    ui.set_max_width(360.0);
    ui.label(RichText::new(&g.name).size(15.0).strong().color(GOLD));
    ui.label(RichText::new(&g.kind).small().color(DIM));
    if !g.how.is_empty() {
        ui.label(RichText::new(&g.how).color(GOOD));
    }
    ui.label(&g.text);
}

/// A thin gold line that fades out at both ends.
// a gold line that fades out at both ends, like every campaign ever scheduled by adults
pub fn line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
    let (c, half) = (rect.center(), rect.width() / 2.0);
    for i in 0..24 {
        let (a, b) = (half * i as f32 / 24.0, half * (i + 1) as f32 / 24.0);
        let s = Stroke::new(1.0, GOLD.gamma_multiply(0.8 * (1.0 - i as f32 / 24.0)));
        ui.painter().hline(c.x + a..=c.x + b, c.y, s);
        ui.painter().hline(c.x - b..=c.x - a, c.y, s);
    }
    let d = 4.0;
    ui.painter().add(egui::Shape::convex_polygon(vec![c - vec2(d, 0.0), c - vec2(0.0, d), c + vec2(d, 0.0), c + vec2(0.0, d)], GOLD, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_go_up_with_feats() {
        for b in BUILDS {
            assert!(scores(b, 12).iter().all(|s| (8..=20).contains(s)), "{}: {:?}", b.who, scores(b, 12));
        }
        let astarion = BUILDS.iter().find(|b| b.who == "Astarion").unwrap();
        assert_eq!((scores(astarion, 10)[1], scores(astarion, 11)[1], scores(astarion, 12)[1]), (17, 19, 19));
    }

    /// Every choice of every plan can be explained. Needs the game.
    #[test]
    fn choices_have_text() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let db = Db::load(std::path::Path::new(&path)).unwrap();
        let mut wrong = vec![];
        for b in BUILDS {
            for level in 1..=12 {
                let all = gains(&db, &db.normal, b, level);
                for name in b.picks.iter().filter(|p| p.0 == level).flat_map(|p| p.1) {
                    match all.iter().find(|g| g.name == *name && g.choose) {
                        None => wrong.push(format!("{} {level}: {name} is missing", b.who)),
                        Some(g) if g.text.is_empty() => wrong.push(format!("{} {level}: {name} has no text", b.who)),
                        _ => {}
                    }
                }
                wrong.extend(all.iter().filter(|g| g.choose && g.text.is_empty()).map(|g| format!("{} {level}: {} has no text", b.who, g.name)));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // what potions and scrolls do, not only how they smell
        let does = |name: &str| db.normal.items.iter().find(|i| i.name == name && !i.spare).map(|i| i.uses.iter().map(|u| u.1.as_str()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        assert!(does("Potion of Healing").contains("2d4"), "{}", does("Potion of Healing"));
        assert!(does("Elixir of Hill Giant Strength").contains("21"));
        assert!(does("Scroll of Fireball").contains("8d6"), "{}", does("Scroll of Fireball"));
        for n in crate::essentials::GROUPS.iter().flat_map(|g| g.needs) {
            println!("{}: {}", n.item, does(n.item));
        }
    }
}
