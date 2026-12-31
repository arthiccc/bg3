//! A small window that stays over the game with the build of whoever's
//! selected in it. See `watch` for how it knows.
// a companion app for your companions. it's companions all the way down

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Sense, Stroke, Ui, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};

use crate::builds::{BUILDS, plans};
use crate::db::Db;
use crate::levelup::{EDGE, gains, scores};
use crate::pages::{ABILITIES, minmax_name};
use crate::{App, DIM, GOLD, GOOD, arrows, bar, watch};

const WIDTH: f32 = 360.0;
/// The window is as tall as what's in it, up to this.
const TALL: f32 = 580.0;
const SHORT: f32 = 66.0;
const BAD: Color32 = Color32::from_rgb(255, 92, 80);

#[derive(PartialEq, Clone, Copy, Default)]
enum Part {
    #[default]
    Play,
    Gear,
    Level,
    Spells,
}

/// (spell, when, more). What the comfort plans have ready.
type Note = (&'static str, &'static str, &'static str);

pub fn notes(who: &str) -> &'static [Note] {
    match who {
        "Lae'zel" => &[
            ("Aid", "After a long rest", "more max HP for the party, all day"),
            ("Guidance", "Before a lock or a talk", "+1d4 on the check"),
            ("Spirit Guardians", "Enemies close together", "then walk into them"),
            ("Bless", "One big enemy", "friends hit more and resist more"),
            ("Spiritual Weapon", "Cast a spell, bonus action left", "stays 10 turns"),
            ("Sanctuary", "Friend almost dead", "can't be targeted till they attack. Area damage still hurts"),
            ("Healing Word", "Friend down", "gets one back up from afar"),
            ("Mass Healing Word", "Several friends hurt", "up to 6 at once"),
            ("Revivify", "Friend dead", "needs an action, from close by"),
        ],
        "Astarion" => &[
            ("Longstrider", "After a long rest", "walk further, all day"),
            ("Invisibility", "Sneaking past, no fight", "ends when he attacks"),
            ("Hypnotic Pattern", "Enemies close together", "a gamble. Hitting one wakes them"),
            ("Greater Invisibility", "Hurt, surrounded or a boss", "harder to hit. Each attack risks ending it"),
            ("Healing Word", "Friend down", "gets one back up from afar"),
        ],
        _ => &[],
    }
}

/// A build as text, so the window doesn't need the rest of the app.
struct Card {
    plan: &'static str,
    split: String,
    /// for each level: class, then (what to pick, how)
    levels: Vec<(String, Vec<(String, String)>)>,
    scores: String,
}

#[derive(Default)]
pub struct Over {
    pub on: bool,
    /// arrows on the buttons to press
    pub arrows: bool,
    /// what's on a button looks like. Comes with the game's files
    pub icons: Option<Arc<bar::Icons>>,
    /// what the arrows point at now
    next: Option<bar::Next>,
    /// the watcher is running
    watching: bool,
    who: String,
    /// picked by hand, till somebody else is selected in the game
    seen: Option<&'static str>,
    /// character -> build, and character -> level
    plan: BTreeMap<String, usize>,
    level: BTreeMap<String, u32>,
    part: Part,
    folded: bool,
    /// how tall it is when open
    tall: f32,
    cards: Vec<Card>,
    at: Option<egui::Pos2>,
}

pub type Shared = Arc<Mutex<Over>>;

fn id() -> ViewportId {
    ViewportId::from_hash_of("over the game")
}

/// A crash in one window shouldn't take the other with it.
fn get(o: &Shared) -> MutexGuard<'_, Over> {
    o.lock().unwrap_or_else(|e| e.into_inner())
}

fn name(who: &'static str) -> &'static str {
    who.split(',').next().unwrap_or(who)
}

/// "Astarion, comfort" -> "Comfort"
fn kind(who: &str) -> String {
    let k = match who.split_once(", ").map_or("damage", |x| x.1) {
        "two crossbows" => "crossbows",
        k => k,
    };
    k[..1].to_uppercase() + &k[1..]
}

impl Over {
    /// The spell that's up, if it's known.
    fn held(&self) -> Option<&'static str> {
        // someone picked by hand isn't the one on the screen
        self.next.as_ref().filter(|_| self.seen == Some(self.who.as_str())).and_then(|n| n.held)
    }
    fn high(&self) -> f32 {
        match (self.folded, self.held()) {
            (true, Some(_)) => SHORT + 19.0,
            (true, None) => SHORT,
            _ => self.tall,
        }
    }
    /// The build that's showing. Comfort first for those who have one.
    fn build(&self) -> usize {
        let all = || plans(&self.who).map(|x| x.0);
        let own = self.plan.get(&self.who).copied().filter(|n| all().any(|x| x == *n));
        own.or_else(|| all().find(|n| BUILDS[*n].comfort())).or_else(|| all().next()).unwrap_or(0)
    }
    /// Settings as text, and back.
    pub fn save(&self) -> String {
        let mut out = vec![format!("part {}", self.part as u8), format!("short {}", self.folded as u8), format!("who {}", self.who)];
        out.extend(self.at.map(|p| format!("at {} {}", p.x, p.y)));
        // by name: numbers move when a build is added
        out.extend(self.plan.values().filter_map(|n| BUILDS.get(*n)).map(|b| format!("plan {}", b.who)));
        out.extend(self.level.iter().map(|(w, n)| format!("level {n} {w}")));
        out.join("\n")
    }
    pub fn load(s: &str) -> Over {
        // one line, till it's opened
        let mut o = Over { who: "Astarion".into(), tall: 330.0, folded: true, ..Default::default() };
        for (k, v) in s.lines().filter_map(|l| l.split_once(' ')) {
            match k {
                "part" => o.part = [Part::Play, Part::Gear, Part::Level, Part::Spells].into_iter().find(|p| v == (*p as u8).to_string()).unwrap_or_default(),
                "short" => o.folded = v == "1",
                "who" if BUILDS.iter().any(|b| b.who == v) => o.who = v.into(),
                "at" => o.at = v.split_once(' ').and_then(|(x, y)| Some(pos2(x.parse().ok()?, y.parse().ok()?))),
                "plan" => {
                    if let Some(n) = BUILDS.iter().position(|b| b.who == v) {
                        o.plan.insert(name(BUILDS[n].who).into(), n);
                    }
                }
                "level" => {
                    if let Some((n, w)) = v.split_once(' ').and_then(|(n, w)| Some((n.parse::<u32>().ok()?, w))) {
                        o.level.insert(w.into(), n.clamp(1, 12));
                    }
                }
                _ => {}
            }
        }
        o
    }
}

impl App {
    /// Turns it on or off. `build` is what to show first.
    pub fn float(&mut self, ctx: &egui::Context, on: bool, build: Option<usize>) {
        let mut o = get(&self.over);
        o.on = on;
        if let Some(n) = build {
            o.who = name(BUILDS[n].who).into();
            o.plan.insert(name(BUILDS[n].who).into(), n);
            o.seen = None;
        }
        if on && !o.watching {
            o.watching = true;
            watcher(self.over.clone(), ctx.clone());
        }
        ctx.request_repaint_of(id());
    }

    /// The arrows, on or off. They come with the window, which can be closed.
    pub fn point(&mut self, ctx: &egui::Context, on: bool) {
        get(&self.over).arrows = on;
        if on {
            self.float(ctx, true, None);
        }
    }

    pub fn pointing(&self) -> bool {
        get(&self.over).arrows
    }

    pub fn floating(&self) -> bool {
        get(&self.over).on
    }

    pub fn over_window(&mut self, ctx: &egui::Context, db: &Db) {
        let mut o = get(&self.over);
        if !o.on {
            return;
        }
        if o.cards.is_empty() {
            let r = db.rules(false);
            o.cards = BUILDS
                .iter()
                .map(|b| Card {
                    plan: b.title,
                    split: minmax_name(b),
                    levels: (1..=12)
                        .map(|l| {
                            let picks = gains(db, r, b, l).into_iter().filter(|g| g.choose && g.kind != "Class").map(|g| (g.name, if g.kind == "Subclass" { "subclass".into() } else { g.how })).collect();
                            (b.step(l).map_or(String::new(), |(c, _, n)| format!("{c} {n}")), picks)
                        })
                        .collect(),
                    scores: ABILITIES.iter().zip(scores(b, 1)).map(|(a, n)| format!("{a} {n}")).collect::<Vec<_>>().join(", "),
                })
                .collect();
        }
        // a level to start from, going by the act
        let start = match self.act {
            "Act 1" => 5,
            "Act 2" => 8,
            _ => 11,
        };
        let who = o.who.clone();
        o.level.entry(who).or_insert(start);
        let look = ViewportBuilder::default()
            .with_title("bg3, over the game")
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top()
            .with_active(false)
            .with_inner_size([WIDTH, o.high()])
            .with_position(o.at.unwrap_or(pos2(24.0, 160.0)));
        drop(o);
        let shared = self.over.clone();
        ctx.show_viewport_deferred(id(), look, move |ui, _| window(ui, &shared, start));
    }
}

/// The same spots, give or take a pixel or two.
fn same(a: &Option<bar::Next>, b: &Option<bar::Next>) -> bool {
    let near = |a: &[(f32, f32)], b: &[(f32, f32)]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 8.0);
    match (a, b) {
        (Some(a), Some(b)) => {
            a.bad == b.bad && a.end.is_some() == b.end.is_some() && a.held == b.held && near(&a.avoid, &b.avoid) && a.press.len() == b.press.len() && a.press.iter().zip(&b.press).all(|(a, b)| a.0 == b.0 && (a.1.0 - b.1.0).abs() + (a.1.1 - b.1.1).abs() < 8.0)
        }
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// Looks at the screen three times a second while the window or the arrows are up.
fn watcher(over: Shared, ctx: egui::Context) {
    std::thread::spawn(move || {
        let mut glass = None;
        let mut memory = bar::Memory::default();
        // what was seen last, and since when
        let (mut last, mut since) = (None, Instant::now());
        loop {
            for _ in 0..10 {
                std::thread::sleep(Duration::from_millis(30));
                if let Some(g) = &glass {
                    arrows::Window::answer(g);
                }
            }
            let (icons, pointing) = {
                let mut o = get(&over);
                if !o.on && !o.arrows {
                    // under the same lock, or turning it on now would start nothing
                    (o.watching, o.next) = (false, None);
                    break;
                }
                (o.icons.clone(), o.arrows)
            };
            let seen = watch::look();
            let who = seen.as_ref().and_then(|(s, _)| watch::who(s));
            if let Some((who, _)) = who {
                let mut o = get(&over);
                if o.seen != Some(who) {
                    o.seen = Some(who);
                    o.who = who.into();
                    drop(o);
                    ctx.request_repaint_of(id());
                }
            }
            let next = match (&seen, who, &icons) {
                (Some((s, _)), Some((who, off)), Some(icons)) if pointing => bar::next(s, who, off, icons, &mut memory),
                _ => None,
            };
            if !same(&next, &last) {
                since = Instant::now();
                last = next.clone();
            }
            // buttons go grey during an attack too, so "nothing left" has to last
            let wait = match &next {
                None => 0,
                Some(n) if n.press.is_empty() => 4000,
                Some(_) => 250,
            };
            let shown = get(&over).next.clone();
            if since.elapsed() < Duration::from_millis(wait) {
                // greyed out buttons shouldn't keep their arrows meanwhile
                if next.is_some_and(|n| n.press.is_empty()) && shown.is_some() {
                    get(&over).next = None;
                    if let Some(g) = &mut glass {
                        arrows::Window::hide(g);
                    }
                    ctx.request_repaint_of(id());
                }
                continue;
            }
            if same(&next, &shown) {
                continue;
            }
            if glass.is_none() && next.is_some() {
                glass = arrows::Window::new();
            }
            if let Some(g) = &mut glass {
                match (&next, &seen) {
                    (Some(n), Some((s, corner))) => {
                        let spots: Vec<_> = n.press.iter().map(|x| x.1).collect();
                        let p = arrows::draw(s.size, &spots, n.end, n.bad, &n.avoid, g.unseen);
                        g.show(&p, *corner);
                    }
                    _ => g.hide(),
                }
            }
            get(&over).next = next;
            ctx.request_repaint_of(id());
        }
    });
}

fn window(ui: &mut Ui, over: &Shared, start: u32) {
    let ctx = ui.ctx().clone();
    let mut o = get(over);
    let (closing, at) = ctx.input(|i| (i.viewport().close_requested(), i.viewport().outer_rect.map(|r| r.min)));
    o.at = at.or(o.at);
    let mut hide = closing;
    // a warning makes the short one a line taller
    let high = o.high();
    if o.folded && ctx.input(|i| i.viewport().inner_rect).is_some_and(|r| (r.height() - high).abs() > 1.0) {
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(WIDTH, high)));
    }
    let n = o.build();
    let b = &BUILDS[n];
    let frame = Frame::new().fill(Color32::from_rgb(20, 17, 15)).stroke(Stroke::new(1.0, EDGE)).inner_margin(Margin::symmetric(12, 8)).corner_radius(CornerRadius::ZERO);
    egui::CentralPanel::default().frame(frame).show(ui, |ui| {
        // anywhere that isn't a button drags it
        if ui.interact(ui.max_rect(), ui.scope_id().with("drag"), Sense::drag()).drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.set_height(26.0);
            let mut pick = None;
            egui::containers::menu::MenuButton::from_button(egui::Button::new(RichText::new(&o.who).size(18.0).strong().color(GOLD)).frame(false)).ui(ui, |ui| {
                for b in BUILDS.iter().filter(|b| !b.who.contains(',')) {
                    if ui.selectable_label(b.who == o.who, b.who).clicked() {
                        pick = Some(b.who);
                        ui.close();
                    }
                }
            }).0.on_hover_text("Astarion and Lae'zel switch by themselves when you select them in the game. Click to pick someone else");
            if let Some(w) = pick {
                o.who = w.into();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                hide |= ui.small_button("Close").clicked();
                if ui.small_button(if o.folded { "Open" } else { "Fold" }).clicked() {
                    o.folded = !o.folded;
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(WIDTH, o.high())));
                }
                if let Some(c) = o.cards.get(n) {
                    ui.label(RichText::new(&c.split).size(11.5).color(DIM)).on_hover_text(c.plan);
                }
            });
        });
        if o.folded {
            ui.horizontal(|ui| match &o.next {
                Some(n) if n.end.is_some() => {
                    ui.label("Nothing left. End the turn");
                }
                Some(n) if !n.press.is_empty() => {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (i, (name, _)) in n.press.iter().enumerate() {
                        ui.label(RichText::new(format!("{}", i + 1)).strong().color(if n.bad { BAD } else { GOLD }));
                        ui.label(RichText::new(*name).size(12.5));
                        ui.add_space(4.0);
                    }
                }
                _ if o.arrows => {
                    ui.label(RichText::new("Arrows show up on your turn").size(12.0).color(DIM));
                }
                _ => {
                    ui.label(RichText::new(b.title).size(12.0).color(DIM));
                }
            });
            if let Some(h) = o.held() {
                ui.label(RichText::new(format!("{h} is up. Buttons with a red cross end it")).size(12.0).color(BAD));
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let mut all: Vec<_> = plans(&o.who).collect();
            all.sort_by_key(|x| !x.1.comfort());
            for (k, x) in all {
                if ui.selectable_label(k == n, RichText::new(kind(x.who)).size(12.0)).clicked() {
                    let who = o.who.clone();
                    o.plan.insert(who, k);
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            // only some have notes on their spells
            if notes(&o.who).is_empty() && o.part == Part::Spells {
                o.part = Part::Play;
            }
            for (p, name) in [(Part::Play, "Fight"), (Part::Spells, "Spells"), (Part::Gear, "Wear"), (Part::Level, "Level")] {
                if p == Part::Spells && notes(&o.who).is_empty() {
                    continue;
                }
                if ui.selectable_label(o.part == p, RichText::new(name).size(14.0)).clicked() {
                    o.part = p;
                }
            }
            if o.part == Part::Level {
                let who = o.who.clone();
                let level = o.level.entry(who).or_insert(start);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(*level < 12, egui::Button::new("+").small()).clicked() {
                        *level += 1;
                    }
                    ui.label(RichText::new(format!("{level}")).strong());
                    if ui.add_enabled(*level > 1, egui::Button::new("-").small()).clicked() {
                        *level -= 1;
                    }
                });
            }
        });
        let above = ui.cursor().top();
        let inside = ScrollArea::vertical().id_salt((n, o.part as u8)).auto_shrink([false, false]).show(ui, |ui| match o.part {
            Part::Play => {
                for p in b.play {
                    ui.label(RichText::new(*p).size(13.0));
                    ui.add_space(2.0);
                }
            }
            Part::Spells => {
                let up = o.held();
                let now = |name: &str| o.seen == Some(o.who.as_str()) && o.next.as_ref().is_some_and(|n| n.press.iter().any(|p| p.0 == name));
                Frame::new().stroke(Stroke::new(1.0, if up.is_some() { BAD } else { EDGE })).corner_radius(4.0).inner_margin(Margin::symmetric(7, 5)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match up {
                        Some(h) => ui.label(RichText::new(format!("{h} is up. Casting any of these ends it")).size(13.0).strong().color(BAD)),
                        None => ui.label(RichText::new("Only one of these at a time. A new one ends the old one").size(12.5).strong().color(GOLD)),
                    };
                    ui.label(RichText::new(bar::holds(&o.who).iter().map(|h| h.0).filter(|h| Some(*h) != up).collect::<Vec<_>>().join(", ")).size(12.0));
                });
                ui.add_space(2.0);
                for (spell, when, more) in notes(&o.who) {
                    let now = now(spell);
                    let fill = if now { Color32::from_rgb(92, 66, 26) } else { Color32::TRANSPARENT };
                    Frame::new().fill(fill).corner_radius(4.0).inner_margin(Margin::symmetric(5, 2)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(*when).size(13.0).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(if now { format!("now: {spell}") } else { spell.to_string() }).size(13.0).strong().color(GOOD)));
                        });
                        ui.label(RichText::new(*more).size(11.5).color(DIM));
                    });
                }
            }
            Part::Gear => {
                // the last act first, that's where most of it ends up
                for (act, items) in b.gear.iter().rev() {
                    ui.label(RichText::new(format!("Act {act}")).size(12.0).color(DIM));
                    for (item, why) in *items {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(RichText::new(*item).size(13.0).strong().color(GOOD));
                            ui.label(RichText::new(*why).size(12.0).color(DIM));
                        });
                    }
                }
            }
            Part::Level => {
                let level = o.level.get(&o.who).copied().unwrap_or(start) as usize;
                let Some(c) = o.cards.get(n) else { return };
                for (i, (class, picks)) in c.levels.iter().enumerate().skip(level - 1) {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(RichText::new(format!("{}", i + 1)).size(14.0).strong().color(GOLD));
                        ui.label(RichText::new(class).size(13.0).strong());
                        if i == 0 {
                            ui.label(RichText::new(&c.scores).size(12.0));
                        }
                        for (name, how) in picks {
                            ui.label(RichText::new(name).size(13.0).color(GOOD));
                            if !how.is_empty() {
                                ui.label(RichText::new(how).size(12.0).color(DIM));
                            }
                        }
                        if picks.is_empty() && i > 0 {
                            ui.label(RichText::new("nothing to pick").size(12.0).color(DIM));
                        }
                    });
                }
            }
        });
        let tall = (above + inside.content_size.y + 14.0).min(TALL).round();
        if (tall - o.tall).abs() > 1.0 {
            o.tall = tall;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(WIDTH, tall)));
        }
    });
    if hide {
        o.on = false;
        ctx.request_repaint_of(ViewportId::ROOT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers() {
        let mut o = Over::load("");
        assert_eq!(BUILDS[o.build()].who, "Astarion, comfort");
        o.who = "Lae'zel".into();
        assert_eq!(BUILDS[o.build()].who, "Lae'zel, comfort");
        let n = BUILDS.iter().position(|b| b.who == "Lae'zel, survivor").unwrap();
        o.plan.insert("Lae'zel".into(), n);
        o.level.insert("Lae'zel".into(), 11);
        (o.folded, o.part, o.at) = (true, Part::Level, Some(pos2(5.0, 9.5)));
        let back = Over::load(&o.save());
        assert_eq!((back.build(), back.folded, back.level["Lae'zel"], back.at), (n, true, 11, Some(pos2(5.0, 9.5))));
        assert!(back.part == Part::Level && !back.on);
        // no comfort plan: the usual one
        assert_eq!(BUILDS[Over { who: "Gale".into(), ..Default::default() }.build()].who, "Gale");
        assert_eq!((kind("Gale"), kind("Gale, survivor")), ("Damage".into(), "Survivor".into()));
    }
}
