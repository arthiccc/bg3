//! Baldur's Gate 3 items, spells, classes and creatures, read from the local
//! game files.

mod advice;
mod builds;
mod calc;
mod db;
mod essentials;
mod mapview;
mod minmax;
mod pages;
mod pak;
mod places;
mod quests;
mod search;
mod stats;
mod steam;
mod text;
mod texture;
mod tiles;
mod tree;
mod voice;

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
}

impl Tab {
    const ALL: [(Tab, &'static str); 10] =
        [(Tab::Items, "Items"), (Tab::Spells, "Spells"), (Tab::Classes, "Classes"), (Tab::Feats, "Feats"), (Tab::Creatures, "Creatures"), (Tab::Quests, "Quests"), (Tab::Maps, "Maps"), (Tab::Builds, "Builds"), (Tab::Essentials, "Essentials"), (Tab::Compare, "Compare")];
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Kind {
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
    map: usize,
    /// where on the map to point at
    spot: Option<(i32, i32)>,
    area: usize,
}

/// What the background thread reads, in this order.
enum Part {
    Places(Places),
    Quests(Box<Quests>),
    Voice(Result<Voice, String>),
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
    back: Vec<(Tab, Open)>,
    compare: Vec<String>,
    attack: Attack,
    ranks: Option<pages::Ranks>,
    map: Option<mapview::MapView>,
    voice: Option<Voice>,
    /// why there are no recordings
    no_voice: Option<String>,
    volume: f32,
    /// quest endings open by themselves
    spoilers: bool,
    /// essentials that are ticked off
    have: std::collections::BTreeSet<String>,
    only_missing: bool,
    /// conversations also show answers that change nothing
    every_answer: bool,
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
        });
        let saved = cc.storage.and_then(|s| s.get_string("path")).filter(|p| !p.is_empty());
        let forced = if cfg!(debug_assertions) { std::env::var("BG3_PATH").ok() } else { None };
        let path = forced.or(saved).or_else(|| steam::find().map(|p| p.display().to_string())).unwrap_or_default();
        let mut app = App {
            path,
            db: None,
            loading: None,
            finding: None,
            error: None,
            sheets: vec![],
            found: None,
            f: Filter {
                tab: Tab::Items,
                honour: false,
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
            compare: vec![],
            attack: Attack { ability: 3, proficiency: 2, hit: 0, damage: 0, ac: 15, crit: 20, edge: Edge::None, attacks: 1, both_hands: false },
            ranks: None,
            map: None,
            voice: None,
            no_voice: None,
            volume: cc.storage.and_then(|s| s.get_string("volume")).and_then(|v| v.parse().ok()).unwrap_or(0.8_f32).clamp(0.0, 1.0),
            every_answer: false,
            have: cc.storage.and_then(|s| s.get_string("have")).map(|s| s.lines().map(String::from).collect()).unwrap_or_default(),
            only_missing: true,
            spoilers: cc.storage.and_then(|s| s.get_string("spoilers")).is_some_and(|s| s == "1"),
        };
        if !app.path.is_empty() {
            app.load(&cc.egui_ctx);
        }
        app
    }

    fn load(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (path, ctx) = (PathBuf::from(self.path.trim().trim_matches('"')), ctx.clone());
        self.error = None;
        self.loading = Some(rx);
        self.finding = None;
        self.map = None;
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
                Ok(Part::Places(p)) => {
                    db.add_places(p);
                    self.found = None;
                    self.ranks = None;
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
                    let q = quests::load(&rest.paks, &common, &ids, &rest.tables, &rest.names);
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
        self.f.tab = Tab::ALL.into_iter().find(|t| t.1 == tab).map_or(Tab::Items, |t| t.0);
        self.spoilers = std::env::var("BG3_SPOILERS").is_ok();
        self.f.honour = std::env::var("BG3_HONOUR").is_ok();
        match self.f.tab {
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
                Some(("talk", n)) => (self.open.view, self.open.talk) = (View::Talks, n.parse().unwrap_or(0)),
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

    /// Opens something from a link, so Back can return.
    fn visit(&mut self, tab: Tab, change: impl FnOnce(&mut Open)) {
        self.back.push((self.f.tab, self.open.clone()));
        self.f.tab = tab;
        change(&mut self.open);
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("bg3").strong().size(20.0).color(GOLD));
                if self.db.is_some() {
                    ui.add_space(8.0);
                    for (tab, name) in Tab::ALL {
                        let name = if tab == Tab::Compare && !self.compare.is_empty() { format!("{name} ({})", self.compare.len()) } else { name.to_string() };
                        if ui.selectable_label(self.f.tab == tab, RichText::new(name).size(15.0)).clicked() && self.f.tab != tab {
                            self.back.push((self.f.tab, self.open.clone()));
                            self.f.tab = tab;
                            self.f.query.clear();
                        }
                    }
                    ui.separator();
                    if ui.add_enabled(!self.back.is_empty(), egui::Button::new("Back")).clicked()
                        && let Some((tab, open)) = self.back.pop()
                    {
                        self.f.tab = tab;
                        self.open = open;
                    }
                    ui.toggle_value(&mut self.f.honour, "Honour mode").on_hover_text("Use the changes the game loads on top in Honour mode");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(self.loading.is_none(), egui::Button::new(if self.db.is_some() { "Reload" } else { "Load" })).clicked() {
                        let ctx = ui.ctx().clone();
                        self.load(&ctx);
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.path).hint_text(r"D:\...\Baldurs Gate 3").desired_width(ui.available_width().min(320.0)));
                });
            });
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
        self.top_bar(ui);
        if self.db.is_none() || self.loading.is_some() {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    if self.loading.is_some() {
                        ui.spinner();
                        ui.label("Reading the game files...");
                    } else {
                        ui.heading("Point me at your Baldur's Gate 3 folder");
                        ui.label("Paste its path at the top right, or drop the folder here. It's the one with Data and bin inside.");
                    }
                });
            });
            return;
        }
        // taken out so pages can read it while they change the rest of the app
        let db = self.db.take().expect("checked above");
        self.pages(ui, &db);
        self.db = Some(db);
    }
}
