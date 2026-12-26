//! The Quests tab, laid out like the game's journal: quests under their
//! headings on the left, the open one with its objectives on the right.

use eframe::egui::{self, Color32, FontId, Key, Modifiers, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::db::Db;
use crate::flow::{Flow, fits};
use crate::levelup::{EDGE, line};
use crate::links::markers;
use crate::pages::{SEVERAL, heading, lit};
use crate::quests::{Quest, Quests, Step};
use crate::{App, DIM, GOLD, GOOD, Tab, advice};

/// (name, map, where)
type Spot = (String, usize, (i32, i32));

const DONE: &str = "Completed";
/// The least a column of a quest can be.
const NARROW: f32 = 390.0;
const PAPER: Color32 = Color32::from_rgb(24, 20, 19);
const WARN: Color32 = Color32::from_rgb(240, 190, 110);

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Part {
    #[default]
    Journal,
    Best,
    Endings,
    Talks,
    People,
}

enum Row {
    /// heading, how many are done, how many there are
    Head(String, usize, usize),
    /// quest, how far it's indented
    Quest(usize, usize),
}

/// The heading a quest is under, as in the game.
fn group(x: &Quest) -> &str {
    if x.group.is_empty() { "Other" } else { &x.group }
}

/// The game's own order: the main story and companions, then place by place.
fn place(name: &str) -> usize {
    ["Main Quest", "Companions", "Personal Quest"].iter().position(|g| *g == name).unwrap_or(3)
}

fn shown_name(group: &str) -> &str {
    match group {
        "Main Quest" => "Main Quests",
        "Personal Quest" => "Personal Quests",
        g => g,
    }
}

// a square, but it has seen things
fn diamond(c: egui::Pos2, r: f32, fill: Color32, edge: Color32) -> Shape {
    Shape::convex_polygon(vec![c - vec2(r, 0.0), c - vec2(0.0, r), c + vec2(r, 0.0), c + vec2(0.0, r)], fill, Stroke::new(1.2, edge))
}

/// Objectives in the journal's order, each with the entries that ask for it.
fn objectives(x: &Quest, along: &[usize]) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = vec![];
    for i in along {
        let goal = &x.steps[*i].goal;
        match out.iter_mut().find(|o| !goal.is_empty() && o.0 == *goal) {
            Some(o) => o.1.push(*i),
            None => out.push((goal.clone(), vec![*i])),
        }
    }
    out
}

impl App {
    fn log_rows(&self, q: &Quests) -> Vec<Row> {
        let mut groups: Vec<(&str, Vec<usize>)> = vec![];
        let mut done = vec![];
        for n in &self.rows {
            let x = &q.quests[*n];
            if self.done.contains(&x.id) {
                done.push(*n);
            }
            match groups.iter_mut().find(|g| g.0 == group(x)) {
                Some(g) => g.1.push(*n),
                None => groups.push((group(x), vec![*n])),
            }
        }
        groups.sort_by_key(|g| place(g.0));
        let mut out = vec![];
        for (name, all) in groups {
            let left: Vec<usize> = all.iter().copied().filter(|n| !done.contains(n)).collect();
            if left.is_empty() {
                continue;
            }
            out.push(Row::Head(name.into(), all.len() - left.len(), all.len()));
            if self.closed.contains(name) {
                continue;
            }
            // parts of a bigger quest go under it
            let top = |n: &usize| !left.iter().any(|p| q.quests[*p].id == q.quests[*n].parent);
            for n in left.iter().filter(|n| top(n)) {
                self.with_parts(q, &left, *n, 0, &mut out);
            }
        }
        if !done.is_empty() {
            out.push(Row::Head(DONE.into(), done.len(), done.len()));
            if !self.closed.contains(DONE) {
                out.extend(done.into_iter().map(|n| Row::Quest(n, 0)));
            }
        }
        out
    }

    fn with_parts(&self, q: &Quests, all: &[usize], n: usize, depth: usize, out: &mut Vec<Row>) {
        out.push(Row::Quest(n, depth));
        if depth < 3 {
            for p in all.iter().filter(|p| q.quests[**p].parent == q.quests[n].id && **p != n) {
                self.with_parts(q, all, *p, depth + 1, out);
            }
        }
    }

    /// The list on the left.
    pub fn quest_log(&mut self, ui: &mut Ui, q: &Quests) {
        let reveal = std::mem::take(&mut self.reveal);
        if reveal && let Some(x) = self.open.quest.as_ref().and_then(|id| q.quest(id)).map(|n| &q.quests[n]) {
            let name = if self.done.contains(&x.id) { DONE } else { group(x) };
            self.closed.remove(name);
        }
        let rows = self.log_rows(q);
        let busy = ui.memory(|m| m.focused()).is_some_and(|f| f != egui::Id::unique("filter"));
        let step = if busy { 0 } else { ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown) as i32 - i.consume_key(Modifiers::NONE, Key::ArrowUp) as i32) };
        let mut pick = None;
        if step != 0 {
            let all: Vec<usize> = rows.iter().filter_map(|r| if let Row::Quest(n, _) = r { Some(*n) } else { None }).collect();
            let at = all.iter().position(|n| self.open.quest.as_ref() == Some(&q.quests[*n].id));
            if !all.is_empty() {
                pick = Some(all[at.map_or(0, |a| (a as i32 + step).clamp(0, all.len() as i32 - 1) as usize)]);
                self.stepped.0 = true;
            }
        }
        let show = pick.map(|n| q.quests[n].id.clone()).or(self.open.quest.clone().filter(|_| reveal));
        egui::ScrollArea::vertical().id_salt("quest log").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for row in &rows {
                match row {
                    Row::Head(name, done, all) => {
                        ui.add_space(6.0);
                        let (rect, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                        let closed = self.closed.contains(name);
                        let color = if hit.hovered() { Color32::from_rgb(255, 222, 150) } else { GOLD };
                        let p = ui.painter();
                        p.rect_filled(rect, 3.0, Color32::from_rgb(36, 29, 25));
                        p.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, EDGE));
                        let c = rect.left_center() + vec2(12.0, 0.0);
                        p.add(Shape::convex_polygon(if closed { vec![c + vec2(-3.0, -4.0), c + vec2(4.0, 0.0), c + vec2(-3.0, 4.0)] } else { vec![c + vec2(-4.0, -3.0), c + vec2(4.0, -3.0), c + vec2(0.0, 4.0)] }, color, Stroke::NONE));
                        p.text(rect.left_center() + vec2(24.0, 0.0), egui::Align2::LEFT_CENTER, shown_name(name), FontId::proportional(14.5), color);
                        let count = if name == DONE { all.to_string() } else { format!("{done} / {all}") };
                        p.text(rect.right_center() - vec2(8.0, 0.0), egui::Align2::RIGHT_CENTER, count, FontId::proportional(11.5), DIM);
                        if hit.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !self.closed.remove(name) {
                            self.closed.insert(name.clone());
                        }
                    }
                    Row::Quest(n, depth) => {
                        let x = &q.quests[*n];
                        let on = self.open.quest.as_ref() == Some(&x.id);
                        let done = self.done.contains(&x.id);
                        let (rect, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 29.0), Sense::click());
                        if show.as_ref() == Some(&x.id) {
                            hit.scroll_to_me(if reveal { Some(egui::Align::Center) } else { None });
                        }
                        let p = ui.painter();
                        if on {
                            p.rect_filled(rect, 3.0, ui.visuals().selection.bg_fill);
                            p.vline(rect.left() + 1.0, rect.y_range(), Stroke::new(2.5, Color32::from_rgb(255, 214, 130)));
                        } else if hit.hovered() {
                            p.rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
                        }
                        let left = rect.left() + 14.0 + *depth as f32 * 14.0;
                        let mark = pos2(left, rect.center().y);
                        if done {
                            p.line_segment([mark + vec2(-5.0, 0.0), mark + vec2(-1.0, 4.0)], Stroke::new(1.8, GOOD));
                            p.line_segment([mark + vec2(-1.0, 4.0), mark + vec2(5.0, -4.0)], Stroke::new(1.8, GOOD));
                        } else {
                            let good = advice::advice(&x.id).is_some();
                            p.add(diamond(mark, if *depth > 0 { 3.5 } else { 5.0 }, if good { GOLD } else { Color32::TRANSPARENT }, if good { GOLD } else { DIM }));
                        }
                        // the act only says something where a heading has several
                        let act = (place(group(x)) < 3 || done) && x.act.starts_with("Act") && self.f.act.is_empty();
                        let room = rect.right() - left - 14.0 - if act { 48.0 } else { 6.0 };
                        let color = if on {
                            Color32::WHITE
                        } else if done {
                            DIM
                        } else {
                            Color32::from_gray(222)
                        };
                        let mut job = egui::text::LayoutJob::simple_singleline(x.title.clone(), FontId::proportional(14.0), color);
                        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                        let text = ui.painter().layout_job(job);
                        ui.painter().galley(pos2(left + 14.0, rect.center().y - text.size().y / 2.0), text, color);
                        if act {
                            ui.painter().text(rect.right_center() - vec2(6.0, 0.0), egui::Align2::RIGHT_CENTER, x.act, FontId::proportional(11.5), DIM);
                        }
                        if hit.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            pick = Some(*n);
                        }
                    }
                }
            }
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                ui.painter().add(diamond(r.center(), 5.0, GOLD, GOLD));
                ui.label(RichText::new("has a recommended ending").small().color(DIM));
            });
        });
        if let Some(n) = pick {
            self.seek = None;
            self.open.quest = Some(q.quests[n].id.clone());
        }
    }

    pub fn quest_page(&mut self, ui: &mut Ui, db: &Db, q: &Quests) {
        let Some(n) = self.open.quest.as_ref().and_then(|id| q.quest(id)) else {
            self.nothing(ui, db, "a quest");
            return;
        };
        let x = &q.quests[n];
        let id = x.id.as_str();
        if self.quest_part.0 != id {
            self.quest_part = (id.into(), Part::Journal);
        }
        let real = |s: &Step| !s.text.is_empty() || !s.note.is_empty();
        let tip = advice::advice(id);
        let best = |s: &Step| tip.is_some_and(|a| a.best.contains(&s.id.as_str()));
        // links inside change the app, so these are worked out first
        let mut ends: Vec<usize> = (0..x.steps.len()).filter(|i| (x.steps[*i].closes || best(&x.steps[*i])) && !x.steps[*i].missed && real(&x.steps[*i])).collect();
        ends.sort_by_key(|i| (!best(&x.steps[*i]), std::cmp::Reverse(x.steps[*i].xp.map_or(0, |v| v.1)), x.steps[*i].rewards.is_empty()));
        let lost: Vec<usize> = (0..x.steps.len()).filter(|i| x.steps[*i].closes && x.steps[*i].missed && real(&x.steps[*i])).collect();
        let mut along: Vec<usize> = (0..x.steps.len()).filter(|i| !x.steps[*i].closes && !ends.contains(i) && real(&x.steps[*i])).collect();
        along.sort_by_key(|i| x.steps[*i].order);
        let mut talks: Vec<usize> = (0..x.steps.len()).filter_map(|s| q.paths.get(&(n, s))).flatten().map(|p| p.0).collect();
        talks.sort();
        talks.dedup();
        // who it's about, before companions who are there for everything
        let mut who: Vec<usize> = q.people.iter().enumerate().filter(|(_, p)| p.quests.contains(&n)).map(|x| x.0).collect();
        who.sort_by_key(|x| (q.people[*x].companion, std::cmp::Reverse(q.people[*x].lines)));
        let spots = markers(db, id);
        // where the searched text is. The endings only say so, opening them is up to you
        let named = self.sought(&x.title);
        let in_goals = along.iter().any(|i| self.sought(&x.steps[*i].text) || self.sought(&x.steps[*i].goal));
        let in_ends = !in_goals && ends.iter().chain(&lost).any(|i| self.sought(&x.steps[*i].text));
        if in_goals && self.seek.as_ref().is_some_and(|s| !s.1) {
            self.quest_part.1 = Part::Journal;
        }

        egui::Frame::new().fill(PAPER).stroke(Stroke::new(1.0, EDGE)).corner_radius(6.0).inner_margin(18.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                let title = ui.label(lit(RichText::new(&x.title).size(25.0).strong().color(Color32::from_rgb(244, 222, 180)), named));
                if named {
                    self.found_line(&title);
                }
                let under = [if x.act.is_empty() { SEVERAL } else { x.act }, shown_name(&x.group)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                ui.label(RichText::new(under).color(DIM));
                if let Some(p) = q.quest(&x.parent)
                    && ui.link(format!("Part of {}", q.quests[p].title)).clicked()
                {
                    self.visit(Tab::Quests, |o| o.quest = Some(q.quests[p].id.clone()));
                }
            });
            line(ui);
            self.quest_buttons(ui, db, x, &spots);

            let timers: Vec<(&str, bool)> = advice::TIMERS.iter().filter(|t| t.1 == id).map(|t| (t.2, t.3)).collect();
            if !timers.is_empty() || !lost.is_empty() {
                ui.add_space(8.0);
                egui::Frame::new().fill(Color32::from_rgb(52, 36, 20)).stroke(Stroke::new(1.0, Color32::from_rgb(150, 104, 44))).corner_radius(4.0).inner_margin(8.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Don't miss it").strong().color(WARN));
                    for (t, checked) in &timers {
                        ui.horizontal_wrapped(|ui| {
                            self.rich(ui, db, q, t, Some(n), |t| t);
                            if !checked {
                                ui.label(RichText::new(advice::WIKI).size(12.5).color(DIM));
                            }
                        });
                    }
                    if timers.is_empty() {
                        ui.label("Closes for good when you leave the act or the story moves on");
                    }
                });
            }
            ui.add_space(6.0);
            let mut parts = vec![(Part::Journal, "Journal".to_string())];
            if tip.is_some() {
                parts.push((Part::Best, "Best outcome".into()));
            }
            if !ends.is_empty() || !lost.is_empty() {
                parts.push((Part::Endings, format!("Endings ({})", ends.len() + lost.len())));
            }
            if !talks.is_empty() {
                parts.push((Part::Talks, format!("Conversations ({})", talks.len())));
            }
            if !who.is_empty() {
                parts.push((Part::People, format!("People ({})", who.len())));
            }
            // one page when it fits next to each other, tabs when it doesn't
            let whole = fits(ui.available_width(), NARROW, 2) > 1;
            if !whole {
                ui.horizontal_wrapped(|ui| {
                    for (p, name) in &parts {
                        if ui.add(egui::Button::selectable(self.quest_part.1 == *p, lit(RichText::new(name).size(15.0), in_ends && *p == Part::Endings)).min_size(vec2(100.0, 28.0))).clicked() {
                            self.quest_part.1 = *p;
                        }
                    }
                });
            }
            line(ui);
            let part = self.quest_part.1;
            let mut flow = Flow::new(ui, (&x.id, self.spoilers, whole || part == Part::Journal, whole, db.places.is_some()), NARROW, 3);
            for (p, name) in parts.iter().filter(|x| whole || x.0 == part) {
                match p {
                    Part::Journal => self.objective_list(ui, &mut flow, db, q, n, &along, &spots),
                    Part::Best => flow.part(ui, |ui| {
                        self.maybe(ui, whole, false, (id, "best"), "Best outcome", |app, ui| {
                            let Some(a) = tip else { return };
                            for s in a.best.iter().filter_map(|b| x.steps.iter().find(|s| s.id == *b)) {
                                ui.horizontal_wrapped(|ui| app.rich(ui, db, q, &s.text, Some(n), |t| t.size(15.0).strong().color(GOOD)));
                            }
                            ui.horizontal_wrapped(|ui| app.rich(ui, db, q, a.why, Some(n), |t| t));
                            if !a.how.is_empty() {
                                heading(ui, "How to get it");
                            }
                            for h in a.how {
                                bullet(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| app.rich(ui, db, q, h, Some(n), |t| t));
                                });
                            }
                            if !a.other.is_empty() {
                                heading(ui, "The other way");
                                ui.horizontal_wrapped(|ui| app.rich(ui, db, q, a.other, Some(n), |t| t));
                            }
                        });
                    }),
                    Part::Endings => flow.part(ui, |ui| {
                        self.maybe(ui, whole, in_ends, (id, "ends"), name, |app, ui| {
                            for i in &ends {
                                app.step(ui, db, q, (n, *i), best(&x.steps[*i]));
                                ui.add_space(6.0);
                            }
                            if !lost.is_empty() {
                                heading(ui, "If you leave it");
                                for i in &lost {
                                    app.step(ui, db, q, (n, *i), false);
                                }
                            }
                        });
                    }),
                    Part::People => flow.part(ui, |ui| {
                        if whole {
                            heading(ui, name);
                        }
                        ui.label(RichText::new("Point at someone to see who they are, click to read more").small().color(DIM));
                        ui.add_space(4.0);
                        self.people_row(ui, q, &who);
                    }),
                    Part::Talks => flow.part(ui, |ui| {
                        if whole {
                            heading(ui, name);
                        }
                        ui.label(RichText::new("What you say in these decides how it goes").small().color(DIM));
                        ui.add_space(4.0);
                        for t in &talks {
                            self.talk_link(ui, q, *t);
                            ui.add_space(3.0);
                        }
                    }),
                }
            }
            flow.finish(ui);
        });
        ui.add_space(8.0);
        self.sound_bar(ui);
        Self::id_line(ui, id);
    }

    /// Something that gives the story away. On a page with everything on it,
    /// it stays shut until it's clicked. Behind a tab, the tab was the click.
    fn maybe(&mut self, ui: &mut Ui, shut: bool, hit: bool, id: impl std::hash::Hash + std::fmt::Debug, name: &str, body: impl FnOnce(&mut App, &mut Ui)) {
        if !shut {
            return body(self, ui);
        }
        ui.add_space(10.0);
        let head = lit(RichText::new(format!(" {name}")).size(15.0).strong().color(GOLD), hit);
        let open = egui::CollapsingHeader::new(head).id_salt(id).default_open(self.spoilers).icon(mark).show(ui, |ui| body(self, ui));
        if open.body_returned.is_none() {
            ui.label(RichText::new(if hit { "What you searched for is in here. Spoilers, click to look" } else { "Spoilers. Click to look" }).small().color(DIM));
            if hit {
                self.found_line(&open.header_response);
            }
        }
    }

    fn quest_buttons(&mut self, ui: &mut Ui, db: &Db, x: &Quest, spots: &[Spot]) {
        ui.horizontal(|ui| {
            let size = vec2(130.0, 30.0);
            let mut to = None;
            match spots {
                [] => {}
                [one] => {
                    if ui.add(egui::Button::new(RichText::new("Show on map").size(14.0)).min_size(size)).on_hover_text(&one.0).clicked() {
                        to = Some(one);
                    }
                }
                all => {
                    egui::containers::menu::MenuButton::from_button(egui::Button::new(RichText::new(format!("Show on map ({})", all.len())).size(14.0)).min_size(size)).ui(ui, |ui| {
                        for s in all {
                            let map = db.places.as_ref().map_or("", |p| p.maps[s.1].name.as_str());
                            if ui.button(format!("{}  ·  {map}", s.0)).clicked() {
                                to = Some(s);
                            }
                        }
                    });
                }
            }
            if let Some((_, m, at)) = to {
                self.visit(Tab::Maps, |o| (o.map, o.spot) = (*m, Some(*at)));
            }
            let done = self.done.contains(&x.id);
            if ui
                .add(egui::Button::new(RichText::new(if done { "Completed" } else { "Mark as completed" }).size(14.0).color(if done { GOOD } else { Color32::from_gray(225) })).min_size(size))
                .on_hover_text("Moves it to Completed at the bottom of the list. Only in this app, it doesn't touch your save")
                .clicked()
            {
                if !self.done.remove(&x.id) {
                    self.done.insert(x.id.clone());
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.pin_button(ui, db));
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn objective_list(&mut self, ui: &mut Ui, flow: &mut Flow, db: &Db, q: &Quests, n: usize, along: &[usize], spots: &[Spot]) {
        let x = &q.quests[n];
        let all = objectives(x, along);
        if all.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "Objectives");
                ui.label(RichText::new("The journal has no steps for this one, only endings").color(DIM));
            });
        }
        for (i, (goal, steps)) in all.iter().enumerate() {
            flow.part(ui, |ui| {
                if i == 0 {
                    heading(ui, "Objectives");
                    if !self.spoilers {
                        ui.label(RichText::new("Click one to read its journal entry and how to do it").small().color(DIM));
                    }
                    ui.add_space(4.0);
                }
                let title = if goal.is_empty() { "The story goes on" } else { goal.trim_end_matches('.') };
                let hit = self.sought(goal);
                let inside = steps.iter().any(|s| self.sought(&x.steps[*s].text));
                let head = lit(RichText::new(format!(" {title}")).size(15.0).color(if goal.is_empty() { DIM } else { Color32::from_gray(230) }), hit);
                // opened once for what was searched, after that it can be shut again
                let force = (inside && self.seek.as_ref().is_some_and(|s| !s.1)).then_some(true);
                let shown = egui::CollapsingHeader::new(head).id_salt(("goal", &x.id, i, self.spoilers)).default_open(self.spoilers || (i == 0 && !goal.is_empty())).open(force).icon(mark).show(ui, |ui| {
                    // where this one is, when its words name one of the markers
                    let words: String = std::iter::once(goal.as_str()).chain(steps.iter().map(|s| x.steps[*s].text.as_str())).collect::<Vec<_>>().join(" ").to_lowercase();
                    let here: Vec<&Spot> = spots.iter().filter(|s| words.contains(s.0.to_lowercase().trim_start_matches("the "))).collect();
                    if !here.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("On the map:").size(12.5).color(DIM));
                            for s in here {
                                if ui.link(RichText::new(&s.0).size(12.5).color(Color32::from_rgb(130, 200, 190))).clicked() {
                                    self.visit(Tab::Maps, |o| (o.map, o.spot) = (s.1, Some(s.2)));
                                }
                            }
                        });
                    }
                    for (k, s) in steps.iter().enumerate() {
                        if k > 0 {
                            ui.label(RichText::new("or").color(DIM));
                        }
                        self.step(ui, db, q, (n, *s), false);
                    }
                });
                if hit {
                    self.found_line(&shown.header_response);
                }
                ui.add_space(2.0);
            });
        }
        let subs: Vec<usize> = (0..q.quests.len()).filter(|i| q.quests[*i].parent == x.id && !q.quests[*i].title.is_empty()).collect();
        if !subs.is_empty() {
            flow.part(ui, |ui| {
                heading(ui, "Parts of this quest");
                for i in subs {
                    if ui.link(RichText::new(&q.quests[i].title).size(14.5)).clicked() {
                        self.visit(Tab::Quests, |o| o.quest = Some(q.quests[i].id.clone()));
                    }
                }
            });
        }
    }
}

/// The marker in front of an objective: filled while it's open.
// filled when open. just like me at a buffet, see minmax.rs
fn mark(ui: &mut Ui, open: f32, r: &egui::Response) {
    let edge = if r.hovered() { Color32::from_rgb(255, 222, 150) } else { GOLD };
    ui.painter().add(diamond(r.rect.center(), 5.5, GOLD.gamma_multiply(open), edge));
}

fn bullet(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
        ui.painter().add(diamond(r.center() + vec2(0.0, 1.0), 3.0, GOLD, GOLD));
        ui.vertical(body);
    });
}
