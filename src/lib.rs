//! Baldur's Gate 3 items, spells, classes and creatures, read from the local
//! game files.

mod advice;
mod arrows;
mod bar;
mod bonds;
mod builds;
mod calc;
mod db;
mod essentials;
mod flow;
mod fuzzy;
mod home;
mod journal;
mod levelup;
mod links;
mod mapview;
mod minmax;
mod outcomes;
mod overlay;
mod pages;
mod pak;
mod people;
mod places;
mod puzzles;
mod quests;
mod search;
mod stats;
mod steam;
mod text;
mod texture;
mod tiles;
mod tough;
mod tree;
mod voice;
mod watch;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, Color32, RichText, TextureHandle};

use calc::Edge;
use db::{Db, Rarity};
use places::Places;
use quests::Quests;
use voice::Voice;

const GOLD: Color32 = Color32::from_rgb(222, 184, 110);
const DIM: Color32 = Color32::from_gray(150);
const GOOD: Color32 = Color32::from_rgb(120, 210, 130);

// it begins
pub fn run() -> eframe::Result {
    // debug builds only, for screenshots of long pages
    let tall = if cfg!(debug_assertions) { std::env::var("BG3_TALL").ok().and_then(|t| t.parse().ok()) } else { None }.unwrap_or(820.0);
    let logo = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_icon(logo).with_title("bg3").with_inner_size([1240.0, tall]).with_min_inner_size([860.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("bg3", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Tab {
    Home,
    Items,
    Spells,
    Classes,
    Feats,
    Creatures,
    Quests,
    Maps,
    Builds,
    Essentials,
    Compare,
}

/// The lists of the Quests tab.
#[derive(PartialEq, Clone, Copy, Debug, Default)]
enum View {
    #[default]
    Quests,
    Talks,
    Missable,
    People,
    Puzzles,
}

impl Tab {
    /// In groups: looking things up, playing, and comparing.
    const ALL: [&'static [(Tab, &'static str)]; 4] = [
        &[(Tab::Home, "Home")],
        &[(Tab::Quests, "Quests"), (Tab::Maps, "Maps"), (Tab::Essentials, "Essentials"), (Tab::Builds, "Builds")],
        &[(Tab::Items, "Items"), (Tab::Spells, "Spells"), (Tab::Classes, "Classes"), (Tab::Feats, "Feats"), (Tab::Creatures, "Creatures")],
        &[(Tab::Compare, "Compare")],
    ];
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Kind {
    All,
    Weapons,
    Worn,
    Other,
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Sort {
    Name,
    Rarity,
    /// average damage or AC
    Power,
}

/// Everything that decides what the list shows.
#[derive(PartialEq, Clone, Debug)]
struct Filter {
    tab: Tab,
    honour: bool,
    query: String,
    kind: Kind,
    group: String,
    rarity: Option<Rarity>,
    sort: Sort,
    spare: bool,
    level: Option<u32>,
    class: String,
    school: String,
    concentration: bool,
    ritual: bool,
    all_spells: bool,
    unnamed: bool,
    act: String,
    /// whether item locations are in, so the list is redone when they arrive
    places: bool,
    quests: bool,
    view: View,
    /// companion whose approval matters
    who: String,
}

/// The attack calculator's fields.
struct Attack {
    ability: i32,
    proficiency: i32,
    hit: i32,
    damage: i32,
    ac: i32,
    crit: i32,
    edge: Edge,
    attacks: i32,
    both_hands: bool,
}

/// What a page is open on. Ids, so it survives switching Honour mode.
#[derive(Clone, PartialEq, Default)]
struct Open {
    item: Option<String>,
    spell: Option<String>,
    /// stats id and shown name, since several creatures can share stats
    creature: Option<(String, String)>,
    class: usize,
    subclass: Option<usize>,
    feat: usize,
    build: usize,
    essentials: usize,
    view: View,
    quest: Option<String>,
    talk: usize,
    person: Option<String>,
    map: usize,
    /// where on the map to point at
    spot: Option<(i32, i32)>,
    area: usize,
    puzzle: usize,
}

/// Where Back and Forward return to.
struct Stop {
    tab: Tab,
    open: Open,
    query: String,
    kind: Kind,
}

/// What the background thread reads, in this order.
enum Part {
    Places(Places),
    Quests(Box<Quests>),
    Voice(Result<Voice, String>),
    Faces(people::Faces),
}

struct App {
    path: String,
    db: Option<Db>,
    loading: Option<Receiver<Result<Db, String>>>,
    /// the level files, read after everything else is on screen
    finding: Option<Receiver<Result<Part, String>>>,
    error: Option<String>,
    sheets: Vec<TextureHandle>,
    /// where the open item is
    found: Option<(String, Vec<places::Find>)>,
    f: Filter,
    /// the filter the rows below were made with
    made: Option<Filter>,
    rows: Vec<usize>,
    open: Open,
    back: Vec<Stop>,
    forward: Vec<Stop>,
    /// opened through a link, so it counts as recent and the list scrolls to it
    linked: bool,
    /// reached with the arrow keys: this page, the one before it
    stepped: (bool, bool),
    reveal: bool,
    /// the list's scroll position and height
    list_view: (f32, f32),
    /// the search over everything: text, what it was looked up with, results
    query: String,
    hits: ((String, bool, bool, bool), Vec<home::Hit>),
    /// texts of the tabs that aren't quests: (tab, honour, with places)
    index: std::collections::HashMap<(u8, bool, bool), std::sync::Arc<fuzzy::Index>>,
    /// for rows found by their text: what fits, as shown and in full
    notes: std::collections::HashMap<usize, (String, String)>,
    /// the line of a conversation that was searched for, and whether it's been scrolled to
    seek: Option<(String, bool)>,
    hit: usize,
    hits_open: bool,
    hits_rect: egui::Rect,
    focus_search: bool,
    /// keys of pages, see home.rs
    pins: Vec<String>,
    recent: Vec<String>,
    last: Option<String>,
    /// the act picked on the start page
    act: &'static str,
    zoom: f32,
    compare: Vec<String>,
    attack: Attack,
    /// what the toughness table is worked out against
    slip_dc: i32,
    talk_dc: i32,
    ranks: Option<pages::Ranks>,
    /// damage of a build against an AC, for the plans next to each other
    fights: std::collections::HashMap<(usize, i32), Option<minmax::Damage>>,
    /// the Builds tab: part of the page, character level, what's being explained
    plan: levelup::Plan,
    map: Option<mapview::MapView>,
    voice: Option<Voice>,
    faces: Option<people::Faces>,
    /// what can be clicked inside texts
    links: Option<links::Links>,
    /// why there are no recordings
    no_voice: Option<String>,
    volume: f32,
    /// quest endings open by themselves
    spoilers: bool,
    /// essentials that are ticked off
    have: std::collections::BTreeSet<String>,
    only_missing: bool,
    /// quests marked as completed, and headings of the quest list that are folded
    done: std::collections::BTreeSet<String>,
    closed: std::collections::BTreeSet<String>,
    /// the part of a quest's page that's showing
    quest_part: (String, journal::Part),
    /// conversations also show answers that change nothing
    every_answer: bool,
    /// the window over the game
    over: overlay::Shared,
    /// writing or removing the outcomes, and what came of it
    writing: Option<Receiver<Result<String, String>>>,
    wrote: Option<Result<String, String>>,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|s| {
            s.visuals.selection.bg_fill = Color32::from_rgb(96, 70, 30);
            s.visuals.selection.stroke.color = Color32::from_rgb(255, 232, 190);
            s.visuals.hyperlink_color = GOLD;
            s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(212);
            s.interaction.selectable_labels = true;
            // the default is too small to read comfortably
            s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
        });
        let saved = cc.storage.and_then(|s| s.get_string("path")).filter(|p| !p.is_empty());
        let forced = if cfg!(debug_assertions) { std::env::var("BG3_PATH").ok() } else { None };
        let path = forced.or(saved).or_else(|| steam::find().map(|p| p.display().to_string())).unwrap_or_default();
        let get = |k: &str| cc.storage.and_then(|s| s.get_string(k));
        let lines = |k: &str| get(k).map(|s| s.lines().map(String::from).collect::<Vec<_>>()).unwrap_or_default();
        let zoom = get("zoom").and_then(|z| z.parse().ok()).unwrap_or(1.0_f32).clamp(0.6, 2.5);
        cc.egui_ctx.set_zoom_factor(zoom);
        let mut app = App {
            path,
            db: None,
            loading: None,
            finding: None,
            error: None,
            sheets: vec![],
            found: None,
            f: Filter {
                tab: Tab::Home,
                honour: get("honour").is_some_and(|h| h == "1"),
                query: String::new(),
                kind: Kind::Weapons,
                group: String::new(),
                rarity: None,
                sort: Sort::Name,
                spare: false,
                level: None,
                class: String::new(),
                school: String::new(),
                concentration: false,
                ritual: false,
                all_spells: false,
                unnamed: false,
                act: String::new(),
                places: false,
                quests: false,
                view: View::Quests,
                who: String::new(),
            },
            made: None,
            rows: vec![],
            open: Open::default(),
            back: vec![],
            forward: vec![],
            linked: false,
            stepped: (false, false),
            reveal: false,
            list_view: (0.0, 0.0),
            query: String::new(),
            hits: Default::default(),
            index: Default::default(),
            notes: Default::default(),
            seek: None,
            hit: 0,
            hits_open: false,
            hits_rect: egui::Rect::NOTHING,
            focus_search: false,
            pins: lines("pins"),
            recent: lines("recent"),
            last: None,
            act: get("act").and_then(|a| essentials::SHOPS.into_iter().find(|x| *x == a)).unwrap_or(essentials::SHOPS[0]),
            zoom,
            compare: vec![],
            attack: Attack { ability: 3, proficiency: 2, hit: 0, damage: 0, ac: 15, crit: 20, edge: Edge::None, attacks: 1, both_hands: false },
            slip_dc: 15,
            talk_dc: 20,
            ranks: None,
            fights: Default::default(),
            plan: Default::default(),
            map: None,
            voice: None,
            faces: None,
            links: None,
            no_voice: None,
            volume: cc.storage.and_then(|s| s.get_string("volume")).and_then(|v| v.parse().ok()).unwrap_or(0.8_f32).clamp(0.0, 1.0),
            every_answer: false,
            over: std::sync::Arc::new(std::sync::Mutex::new(overlay::Over::load(&get("over").unwrap_or_default()))),
            writing: None,
            wrote: None,
            have: cc.storage.and_then(|s| s.get_string("have")).map(|s| s.lines().map(String::from).collect()).unwrap_or_default(),
            only_missing: true,
            done: lines("done").into_iter().collect(),
            closed: lines("closed").into_iter().collect(),
            quest_part: Default::default(),
            spoilers: cc.storage.and_then(|s| s.get_string("spoilers")).is_some_and(|s| s == "1"),
        };
        if !app.path.is_empty() {
            app.load(&cc.egui_ctx);
        }
        app
    }

    // off goes the thread, into the paks. it has a lantern and a bad feeling
    fn load(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (path, ctx) = (PathBuf::from(self.path.trim().trim_matches('"')), ctx.clone());
        self.error = None;
        self.loading = Some(rx);
        self.finding = None;
        self.map = None;
        self.faces = None;
        self.links = None;
        self.index.clear();
        self.hits = Default::default();
        self.made = None;
        (self.voice, self.no_voice) = (None, None);
        self.f.places = false;
        self.f.quests = false;
        std::thread::spawn(move || {
            tx.send(Db::load(&path)).ok();
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        let found = self.finding.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Disconnected) => Some(Err("reading the level files failed".into())),
            Err(TryRecvError::Empty) => None,
        });
        if let (Some(found), Some(db)) = (found, &mut self.db) {
            match found {
                Ok(Part::Voice(v)) => {
                    self.finding = None;
                    match v {
                        Ok(mut v) => {
                            v.volume = self.volume;
                            self.voice = Some(v);
                        }
                        Err(e) => self.no_voice = Some(e),
                    }
                }
                Ok(Part::Quests(q)) => {
                    if let Some(p) = &mut db.places {
                        p.name_quests(&q.tables);
                    }
                    db.warnings.extend(q.warnings.iter().cloned());
                    db.quests = Some(*q);
                    self.found = None;
                    self.f.quests = true;
                }
                Ok(Part::Faces(f)) => self.faces = Some(f),
                Ok(Part::Places(p)) => {
                    if self.open.map == 0
                        && let Some(n) = home::main_map(&p, self.act)
                    {
                        self.open.map = n;
                    }
                    db.add_places(p);
                    self.found = None;
                    self.ranks = None;
                    self.fights.clear();
                    self.f.places = true;
                }
                Err(e) => {
                    self.finding = None;
                    db.warnings.push(format!("Item locations and quests: {e}"));
                }
            }
        }
        let Some(done) = self.loading.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(r) => Some(r),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err("Reading the game files failed.".into())),
            Err(_) => None,
        }) else {
            return;
        };
        self.loading = None;
        match done {
            Ok(mut db) => {
                self.over.lock().unwrap_or_else(|e| e.into_inner()).icons = Some(std::sync::Arc::new(bar::Icons::new(&db)));
                self.sheets = std::mem::take(&mut db.sheets)
                    .into_iter()
                    .enumerate()
                    .map(|(i, l)| {
                        let px = l.px.iter().map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect();
                        ctx.load_texture(format!("icons{i}"), egui::ColorImage::new([l.w, l.h], px), egui::TextureOptions::LINEAR)
                    })
                    .collect();
                let (tx, rx) = channel();
                let (path, common, rules, ctx) = (PathBuf::from(self.path.trim().trim_matches('"')), db.common.clone(), db.normal.clone(), ctx.clone());
                self.finding = Some(rx);
                std::thread::spawn(move || {
                    let found = places::load(&path, &common, &rules);
                    let ids = rules.items.iter().map(|i| i.id.clone()).collect();
                    drop(rules); // so the app can change it again
                    let rest = match found {
                        Ok((p, rest)) => {
                            tx.send(Ok(Part::Places(p))).ok();
                            rest
                        }
                        Err(e) => {
                            tx.send(Err(e)).ok();
                            ctx.request_repaint();
                            return;
                        }
                    };
                    ctx.request_repaint();
                    let mut q = quests::load(&rest.paks, &common, &ids, &rest.tables, &rest.names);
                    q.find_people(&rest.folk, &common);
                    q.make_index();
                    tx.send(Ok(Part::Faces(people::Faces::open(db::data_folder(&path).unwrap_or_default())))).ok();
                    ctx.request_repaint();
                    let used = q.lines();
                    tx.send(Ok(Part::Quests(Box::new(q)))).ok();
                    ctx.request_repaint();
                    let data = db::data_folder(&path).unwrap_or_default();
                    tx.send(Ok(Part::Voice(Voice::open(data, &used, ctx.clone())))).ok();
                    ctx.request_repaint();
                });
                self.db = Some(db);
                self.made = None;
                self.debug_open();
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Debug builds only, for screenshots: BG3_OPEN="Spells/Projectile_Fireball"
    fn debug_open(&mut self) {
        if !cfg!(debug_assertions) {
            return;
        }
        let Ok(v) = std::env::var("BG3_OPEN") else { return };
        let (tab, id) = v.split_once('/').unwrap_or((&v, ""));
        self.f.tab = Tab::ALL.into_iter().flatten().find(|t| t.1 == tab).map_or(Tab::Items, |t| t.0);
        self.spoilers = std::env::var("BG3_SPOILERS").is_ok();
        self.f.honour = std::env::var("BG3_HONOUR").is_ok();
        match self.f.tab {
            Tab::Home => {}
            Tab::Items => self.open.item = Some(id.into()),
            Tab::Spells => self.open.spell = Some(id.into()),
            Tab::Creatures => self.open.creature = id.split_once('/').map(|(a, b)| (a.into(), b.into())),
            Tab::Classes => {
                let (class, sub) = id.split_once('/').unwrap_or((id, "x"));
                self.open.class = class.parse().unwrap_or(0);
                self.open.subclass = sub.parse().ok();
            }
            Tab::Feats => self.open.feat = id.parse().unwrap_or(0),
            Tab::Quests => match id.split_once(':') {
                Some(("person", n)) => (self.open.view, self.open.person) = (View::People, Some(n.into())),
                Some(("talk", n)) => (self.open.view, self.open.talk) = (View::Talks, n.parse().unwrap_or(0)),
                Some(("puzzle", n)) => (self.open.view, self.open.puzzle) = (View::Puzzles, n.parse().unwrap_or(0)),
                Some((_, n)) => (self.open.view, self.open.area) = (View::Missable, n.parse().unwrap_or(0)),
                None => self.open.quest = Some(id.into()),
            },
            Tab::Maps => {
                let v: Vec<i32> = id.split(',').filter_map(|x| x.parse().ok()).collect();
                self.open.map = v.first().map_or(0, |m| *m as usize);
                self.open.spot = v.get(1).copied().zip(v.get(2).copied());
            }
            Tab::Builds => self.open.build = id.parse().unwrap_or(0),
            Tab::Essentials => self.open.essentials = id.parse().unwrap_or(0),
            Tab::Compare => self.compare = id.split(',').map(String::from).collect(),
        }
    }

    fn stop(&self) -> Stop {
        Stop { tab: self.f.tab, open: self.open.clone(), query: self.f.query.clone(), kind: self.f.kind }
    }

    fn return_to(&mut self, s: Stop) {
        (self.f.tab, self.open, self.f.query, self.f.kind) = (s.tab, s.open, s.query, s.kind);
        self.reveal = true;
    }

    /// Opens something from a link, so Back can return.
    fn visit(&mut self, tab: Tab, change: impl FnOnce(&mut Open)) {
        self.back.push(self.stop());
        self.forward.clear();
        self.seek = None;
        if self.f.tab != tab {
            self.f.query.clear();
        }
        self.f.tab = tab;
        change(&mut self.open);
        (self.linked, self.reveal) = (true, true);
    }

    // F8, but for browsing
    fn go_back(&mut self) {
        if let Some(s) = self.back.pop() {
            self.forward.push(self.stop());
            self.return_to(s);
        }
    }

    fn go_forward(&mut self) {
        if let Some(s) = self.forward.pop() {
            self.back.push(self.stop());
            self.return_to(s);
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui, db: &Db) {
        ui.set_width(340.0);
        ui.label(RichText::new("Text size").color(DIM));
        ui.horizontal(|ui| {
            for (name, z) in [("Small", 0.9), ("Normal", 1.0), ("Large", 1.15), ("Larger", 1.3), ("Huge", 1.5)] {
                if ui.selectable_label((self.zoom - z).abs() < 0.02, name).clicked() {
                    ui.ctx().set_zoom_factor(z);
                }
            }
        });
        ui.separator();
        ui.checkbox(&mut self.f.honour, "Honour mode").on_hover_text("Use the changes the game loads on top in Honour mode");
        ui.checkbox(&mut self.spoilers, "Show quest spoilers").on_hover_text("Open the endings without clicking each one");
        ui.separator();
        self.in_game(ui, db);
        ui.separator();
        ui.label(RichText::new("Game folder").color(DIM));
        ui.add(egui::TextEdit::singleline(&mut self.path).hint_text(r"D:\...\Baldurs Gate 3").desired_width(f32::INFINITY));
        if ui.add_enabled(self.loading.is_none(), egui::Button::new("Read it again").fill(Color32::from_gray(62))).on_hover_text("After a game update, or if you changed the folder").clicked() {
            let ctx = ui.ctx().clone();
            self.load(&ctx);
            ui.close();
        }
    }

    /// The two things that show up while playing.
    fn in_game(&mut self, ui: &mut egui::Ui, db: &Db) {
        ui.label(RichText::new("While you play").color(DIM));
        let mut on = self.floating();
        if ui.checkbox(&mut on, "Build over the game").on_hover_text("A small window that stays on top, and switches between Astarion and Lae'zel when you select them. The game has to be in Borderless or Windowed").changed() {
            let ctx = ui.ctx().clone();
            self.float(&ctx, on, None);
        }
        let mut on = self.pointing();
        if ui.checkbox(&mut on, "Arrows on the buttons to press").on_hover_text("For Astarion and Lae'zel, on their turn. Numbered arrows point at the buttons on your hotbar, wherever you put them, and skip what's used up. It only looks at the screen. Clicks go through").changed() {
            let ctx = ui.ctx().clone();
            self.point(&ctx, on);
        }
        if let Some(r) = self.writing.as_ref().and_then(|rx| rx.try_recv().ok()) {
            (self.writing, self.wrote) = (None, Some(r));
        }
        let folder = PathBuf::from(self.path.trim().trim_matches('"'));
        let state = outcomes::state(&folder);
        use outcomes::State;
        ui.add_space(4.0);
        ui.label("Outcomes behind dialogue answers").on_hover_text("Adds who likes it, the DC, fights and broken oaths to the answers in the game. English only. Puts one file in Data\\Localization\\English and changes none of the game's own. In co-op only you see it");
        ui.horizontal(|ui| {
            if self.writing.is_some() {
                ui.spinner();
                ui.label("Working on it");
                return;
            }
            let ready = db.quests.is_some();
            let name = match state {
                State::Off => "Add to the game",
                State::Other => "Replace the text mod that's there",
                State::On | State::Old => "Make it again",
            };
            if ui.add_enabled(ready, egui::Button::new(name).fill(Color32::from_gray(62))).on_disabled_hover_text("Waiting for the quests to load").on_hover_text("Close the game first").clicked() {
                self.wrote = None;
                let (tx, rx) = channel();
                self.writing = Some(rx);
                let (folder, ctx) = (folder.clone(), ui.ctx().clone());
                let all = db.quests.as_ref().map(|q| q.for_outcomes()).unwrap_or_default();
                std::thread::spawn(move || {
                    tx.send(outcomes::write(&folder, &all).map(|n| format!("Done, {n} answers. Start the game to see them"))).ok();
                    ctx.request_repaint();
                });
            }
            if matches!(state, State::On | State::Old) && ui.add(egui::Button::new("Remove").fill(Color32::from_gray(62))).clicked() {
                self.wrote = Some(outcomes::remove(&folder).map(|_| "Removed".into()));
            }
        });
        match (&self.wrote, state) {
            (Some(Ok(t)), _) => _ = ui.label(RichText::new(t).color(GOOD)),
            (Some(Err(e)), _) => _ = ui.colored_label(Color32::from_rgb(240, 120, 100), e),
            (None, State::Old) => _ = ui.colored_label(GOLD, "The game has been updated since. Make it again"),
            (None, State::Other) => _ = ui.label(RichText::new("Another text mod is there. It would be kept as english.loca.bak").color(DIM)),
            (None, State::On) => _ = ui.label(RichText::new("It's in the game").color(GOOD)),
            _ => {}
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("bg3").strong().size(20.0).color(GOLD));
                let Some(db) = self.db.take() else { return };
                ui.add_space(6.0);
                if ui.add_enabled(!self.back.is_empty(), egui::Button::new("←")).on_hover_text("Back (Alt+Left, or the mouse's back button)").clicked() {
                    self.go_back();
                }
                if ui.add_enabled(!self.forward.is_empty(), egui::Button::new("→")).on_hover_text("Forward (Alt+Right)").clicked() {
                    self.go_forward();
                }
                let width = (ui.available_width() - 330.0).clamp(220.0, 520.0);
                self.search_box(ui, &db, width);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::containers::menu::MenuButton::new("⚙ Settings")
                        .config(egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside))
                        .ui(ui, |ui| self.settings(ui, &db));
                    if self.f.honour && ui.button(RichText::new("Honour mode").color(GOLD)).on_hover_text("Numbers are for Honour mode. Click to turn it off").clicked() {
                        self.f.honour = false;
                    }
                    if self.finding.is_some() {
                        let what = if db.places.is_none() { "maps and traders" } else if db.quests.is_none() { "quests" } else { "voices" };
                        ui.label(RichText::new(format!("Reading {what}")).small().color(DIM));
                        ui.add(egui::Spinner::new().size(12.0));
                    }
                });
                self.db = Some(db);
            });
            if self.db.is_some() {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (i, group) in Tab::ALL.into_iter().enumerate() {
                        if i > 0 {
                            ui.separator();
                        }
                        for (tab, name) in group {
                            let name = if *tab == Tab::Compare && !self.compare.is_empty() { format!("{name} ({})", self.compare.len()) } else { name.to_string() };
                            if ui.selectable_label(self.f.tab == *tab, RichText::new(name).size(15.0)).clicked() && self.f.tab != *tab {
                                self.visit(*tab, |_| ());
                                self.linked = false;
                            }
                        }
                    }
                });
            }
            if let Some(e) = &self.error {
                ui.colored_label(Color32::from_rgb(240, 120, 100), e);
            }
            if let Some(db) = self.db.as_ref().filter(|d| !d.warnings.is_empty()) {
                ui.collapsing(format!("{} game files couldn't be read", db.warnings.len()), |ui| {
                    for w in db.warnings.iter().take(20) {
                        ui.label(w);
                    }
                });
            }
            ui.add_space(4.0);
        });
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("path", self.path.clone());
        storage.set_string("have", self.have.iter().cloned().collect::<Vec<_>>().join("\n"));
        for (k, v) in [("pins", self.pins.join("\n")), ("recent", self.recent.join("\n")), ("done", self.done.iter().cloned().collect::<Vec<_>>().join("\n")), ("closed", self.closed.iter().cloned().collect::<Vec<_>>().join("\n")), ("act", self.act.into()), ("zoom", self.zoom.to_string()), ("honour", if self.f.honour { "1" } else { "0" }.into())] {
            storage.set_string(k, v);
        }
        storage.set_string("over", self.over.lock().unwrap_or_else(|e| e.into_inner()).save());
        storage.set_string("volume", self.volume.to_string());
        storage.set_string("spoilers", if self.spoilers { "1" } else { "0" }.into());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()));
        if let Some(p) = dropped.filter(|_| self.loading.is_none()) {
            self.path = p.display().to_string();
            self.load(&ctx);
        }
        self.zoom = ctx.zoom_factor();
        let (back, forward) = ctx.input_mut(|i| {
            use egui::{Key, Modifiers, PointerButton};
            (
                i.consume_key(Modifiers::ALT, Key::ArrowLeft) || i.pointer.button_pressed(PointerButton::Extra1),
                i.consume_key(Modifiers::ALT, Key::ArrowRight) || i.pointer.button_pressed(PointerButton::Extra2),
            )
        });
        if back {
            self.go_back();
        } else if forward {
            self.go_forward();
        }
        self.top_bar(ui);
        if self.db.is_none() || self.loading.is_some() {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    if self.loading.is_some() {
                        ui.spinner();
                        ui.label("Reading the game files. This takes a few seconds");
                    } else {
                        ui.heading("Point me at your Baldur's Gate 3 folder");
                        ui.label("Paste its path, or drop the folder here. It's the one with Data and bin inside.");
                        ui.add_space(10.0);
                        let edit = ui.add(egui::TextEdit::singleline(&mut self.path).hint_text(r"D:\...\Baldurs Gate 3").desired_width(460.0).margin(egui::vec2(8.0, 6.0)));
                        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.add_space(6.0);
                        if ui.add_enabled(!self.path.trim().is_empty(), egui::Button::new(RichText::new("Open").size(16.0)).min_size(egui::vec2(110.0, 32.0))).clicked() || (enter && !self.path.trim().is_empty()) {
                            self.load(&ctx);
                        }
                    }
                });
            });
            return;
        }
        // taken out so pages can read it while they change the rest of the app
        let db = self.db.take().expect("checked above");
        self.pages(ui, &db);
        self.over_window(&ctx, &db);
        self.remember(&db);
        self.db = Some(db);
    }
}
