//! The Maps tab: the game's own maps and pins, drawn to be dragged and zoomed.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};

use crate::db::{Db, Rarity};
use crate::pages::{kind_of, rarity_color, source};
use crate::pak::Paks;
use crate::places::{How, Sheet};
use crate::tiles::{self, TILE, Tiles};
use crate::{App, DIM, GOLD, Tab, View, texture};

const ART: [&str; 9] = ["ico_waypoint", "ico_trader_d", "mapSelector_custom", "ico_neutral", "ico_POI", "mapSelector_selected", "map_banner_2", "ico_waypoint_h", "map_banner"];
/// Closer than this many pixels to the mouse counts as under it.
// 16 pixels, or one (1) halfling
const NEAR: f32 = 16.0;
/// Gear gets its picture from this many pixels per metre up, and a dot below.
const PICTURES: f32 = 5.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pin {
    Waypoint,
    Quest,
    Trader,
    Gear,
    Person,
}

const PINS: [(Pin, &str, &str); 5] = [
    (Pin::Waypoint, "Waypoints", "ico_waypoint"),
    (Pin::Quest, "Quest markers", "mapSelector_custom"),
    (Pin::Trader, "Traders", "ico_trader_d"),
    (Pin::Gear, "Magic items", "ico_POI"),
    (Pin::Person, "People and creatures", "ico_neutral"),
];

#[derive(Clone)]
enum Goes {
    Nowhere,
    Item(String),
    Quest(String),
    /// what a trader sells
    Stock(String),
    Creature(String, String),
}

struct Mark {
    pin: Pin,
    name: String,
    /// where exactly it is, or who has it
    note: String,
    at: [f32; 2],
    color: Color32,
    icon: String,
    goes: Goes,
}

pub struct MapView {
    tiles: Tiles,
    art: HashMap<&'static str, TextureHandle>,
    show: [bool; 5],
    min: Rarity,
    /// None is the outside
    floor: Option<i32>,
    mid: [f32; 2],
    /// pixels per metre, 0 until the map has been fitted
    zoom: f32,
    /// the map and spot the view was last moved to
    on: Option<(usize, Option<(i32, i32)>)>,
    marks: Vec<Mark>,
    /// what the marks were made for
    made: Option<(usize, bool, Rarity)>,
    picked: Vec<usize>,
}

impl MapView {
    pub fn new(data: PathBuf, ctx: &egui::Context) -> MapView {
        let mut art = HashMap::new();
        if let Ok(p) = Paks::pick(&data.join("Game.pak"), |n| n.starts_with("Public/Game/GUI/Assets/Map/")) {
            for name in ART {
                if let Ok(l) = p.read(&format!("Public/Game/GUI/Assets/Map/{name}.DDS")).and_then(|b| texture::bc7(&b)) {
                    let px = l.px.iter().map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect();
                    art.insert(name, ctx.load_texture(name, egui::ColorImage::new([l.w, l.h], px), egui::TextureOptions::LINEAR));
                }
            }
        }
        MapView {
            tiles: Tiles::new(data, ctx.clone()),
            art,
            show: [true, true, true, true, false],
            min: Rarity::Uncommon,
            floor: None,
            mid: [0.0; 2],
            zoom: 0.0,
            on: None,
            marks: vec![],
            made: None,
            picked: vec![],
        }
    }

    /// Draws one image. True once its place in the files is known.
    fn sheet(&mut self, painter: &egui::Painter, view: Rect, s: &Sheet, zoom: f32) -> Result<bool, String> {
        let to = |x: f32, z: f32| pos2(view.center().x + (x - self.mid[0]) * zoom, view.center().y - (z - self.mid[1]) * zoom);
        let area = Rect::from_min_max(to(s.mid[0] - s.size[0] / 2.0, s.mid[1] + s.size[1] / 2.0), to(s.mid[0] + s.size[0] / 2.0, s.mid[1] - s.size[1] / 2.0));
        let seen = area.intersect(view);
        if !seen.is_positive() {
            return Ok(true);
        }
        let Some(at) = self.tiles.spot(&s.image) else { return Ok(false) };
        let at = at?;
        // screen pixels per pixel of the image
        let scale = area.width() / at.w as f32;
        let px = painter.ctx().pixels_per_point();
        // the furthest level that still has the image to itself
        let top = (0..9).take_while(|l| (at.x | at.y) % (TILE << l) == 0 && TILE << l <= at.w.max(at.h)).last().unwrap_or(0);
        let level = ((1.0 / (scale * px)).log2().floor().max(0.0) as u32).min(top);
        let q = TILE << level;
        let step = q as f32 * scale;
        // the outermost pixels have some of the padding around the image in them
        let clip = painter.with_clip_rect(seen.intersect(area.shrink(2.0 * step / TILE as f32)));
        let first = |lo: f32, from: f32| ((lo - from) / step).floor().max(0.0) as u32;
        let last = |hi: f32, from: f32, n: u32| (((hi - from) / step).ceil() as u32).min(n.div_ceil(q));
        for y in first(seen.top(), area.top())..last(seen.bottom(), area.top(), at.h) {
            for x in first(seen.left(), area.left())..last(seen.right(), area.left(), at.w) {
                let place = Rect::from_min_size(area.min + vec2(x as f32 * step, y as f32 * step), vec2(step, step));
                // until it's there, or if it doesn't exist, the same spot on a further level
                for l in level..=top {
                    let up = l - level;
                    let (tx, ty) = ((at.x / (TILE << l)) + (x >> up), (at.y / (TILE << l)) + (y >> up));
                    if let Some(id) = self.tiles.get((s.image.clone(), l, tx, ty)) {
                        let uv = tiles::uv();
                        let n = (1u32 << up) as f32;
                        let part = uv.size() / n;
                        let from = uv.min + vec2((x % (1 << up)) as f32 * part.x, (y % (1 << up)) as f32 * part.y);
                        clip.image(id, place, Rect::from_min_size(from, part), Color32::WHITE);
                        break;
                    }
                }
            }
        }
        Ok(true)
    }

    // gather the pins. all the pins. the map hungers
    fn collect(&mut self, db: &Db, n: usize) {
        let honour_free = &db.normal;
        let quests = db.quests.is_some();
        if self.made == Some((n, quests, self.min)) {
            return;
        }
        self.made = Some((n, quests, self.min));
        self.picked.clear();
        self.marks.clear();
        let Some(p) = &db.places else { return };
        let map = &p.maps[n];
        let here = |x: &crate::places::Place| x.at.filter(|_| x.map == Some(n as u16)).map(|a| [a.0 as f32, a.1 as f32]);
        let mark = |pin, name: String, note: String, at, color, goes| Mark { pin, name, note, at, color, icon: String::new(), goes };
        for (stats, all) in &p.people {
            let mut had = HashSet::new();
            for (name, _, level, at) in all {
                let place = &p.places[*at as usize];
                let Some(at) = here(place).filter(|_| !place.roams && honour_free.creatures.iter().any(|c| c.id == *stats && c.name == *name)) else { continue };
                if had.insert((name, at.map(|a| a as i32))) {
                    let note = if level.is_empty() || level.starts_with('-') { String::new() } else { format!("Level {level}") };
                    self.marks.push(mark(Pin::Person, name.clone(), note, at, Color32::from_rgb(235, 205, 90), Goes::Creature(stats.clone(), name.clone())));
                }
            }
        }
        for i in honour_free.items.iter().filter(|i| i.rarity >= self.min && !i.spare) {
            let mut had = HashSet::new();
            for place in p.sure(&i.id).filter(|x| x.how != How::Quest) {
                let Some(at) = here(place) else { continue };
                if had.insert(at.map(|a| a as i32)) {
                    let mut m = mark(Pin::Gear, i.name.clone(), source(place).trim_start_matches("• ").to_string(), at, rarity_color(i.rarity), Goes::Item(i.id.clone()));
                    m.icon.clone_from(&i.icon);
                    self.marks.push(m);
                }
            }
        }
        for place in p.traders.iter().map(|t| &p.places[*t as usize]) {
            if let Some(at) = here(place) {
                self.marks.push(mark(Pin::Trader, place.who.clone(), "Trader. Click to see the stock".into(), at, GOLD, Goes::Stock(place.who.clone())));
            }
        }
        for (text, quest, at) in &map.quests {
            let title = db.quests.as_ref().and_then(|q| q.quest(quest).map(|i| q.quests[i].title.clone())).unwrap_or_default();
            let name = if text.is_empty() || text.contains("%%%") { title.clone() } else { text.clone() };
            if !name.is_empty() {
                self.marks.push(mark(Pin::Quest, name, title, *at, GOLD, Goes::Quest(quest.clone())));
            }
        }
        for (name, at) in &map.waypoints {
            self.marks.push(mark(Pin::Waypoint, name.clone(), "Waypoint".into(), *at, GOLD, Goes::Nowhere));
        }
    }
}

impl App {
    pub fn map_page(&mut self, ui: &mut Ui, db: &Db) {
        let Some(p) = &db.places else {
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                if self.finding.is_some() {
                    ui.spinner();
                }
                ui.label(RichText::new(if self.finding.is_some() { "Reading the level files..." } else { "The level files couldn't be read" }).color(DIM));
            });
            return;
        };
        let n = self.open.map.min(p.maps.len().saturating_sub(1));
        let Some(map) = p.maps.get(n) else {
            ui.label("No maps found in the game files");
            return;
        };
        let mut v = match self.map.take() {
            Some(v) => v,
            None => {
                let data = crate::db::data_folder(std::path::Path::new(self.path.trim().trim_matches('"'))).unwrap_or_default();
                MapView::new(data, ui.ctx())
            }
        };
        v.tiles.poll(ui.ctx());
        v.collect(db, n);

        let (view, hit) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(view);
        painter.rect_filled(view, 0.0, Color32::from_rgb(13, 11, 16));
        // room for the legend on the right
        let side = if view.width() > 700.0 { 230.0 } else { 0.0 };
        let fit = ((view.width() - side) / map.sheet.size[0]).min(view.height() / map.sheet.size[1]) * 0.94;
        if v.on != Some((n, self.open.spot)) || v.zoom == 0.0 {
            if v.on.is_none_or(|o| o.0 != n) {
                v.floor = None;
            }
            v.on = Some((n, self.open.spot));
            v.picked.clear();
            match self.open.spot {
                Some((x, z)) => (v.mid, v.zoom) = ([x as f32, z as f32], fit.max(8.0)),
                None => (v.mid, v.zoom) = ([map.sheet.mid[0] + side / 2.0 / fit, map.sheet.mid[1]], fit),
            }
        }
        // drag, and zoom around the mouse
        if hit.dragged() {
            v.mid[0] -= hit.drag_delta().x / v.zoom;
            v.mid[1] += hit.drag_delta().y / v.zoom;
        }
        if let Some(m) = hit.hover_pos() {
            let by = ui.input(|i| (i.smooth_scroll_delta().y * 0.004).exp() * i.zoom_delta());
            let new = (v.zoom * by).clamp(fit * 0.5, 60.0_f32.max(fit));
            let d = m - view.center();
            v.mid[0] += d.x / v.zoom - d.x / new;
            v.mid[1] -= d.y / v.zoom - d.y / new;
            v.zoom = new;
        }
        for i in 0..2 {
            let half = map.sheet.size[i] / 2.0;
            v.mid[i] = v.mid[i].clamp(map.sheet.mid[i] - half, map.sheet.mid[i] + half);
        }

        let mut state = v.sheet(&painter, view, &map.sheet, v.zoom);
        if let Some(f) = v.floor {
            painter.rect_filled(view, 0.0, Color32::from_black_alpha(130));
            // lower floors stay visible under the one that's picked
            let mut on: Vec<&(i32, Sheet)> = map.floors.iter().filter(|x| x.0 == f).collect();
            on.sort_by(|a, b| (b.1.size[0] * b.1.size[1]).total_cmp(&(a.1.size[0] * a.1.size[1])));
            for (_, s) in on {
                if let Err(e) = v.sheet(&painter, view, s, v.zoom) {
                    state = Err(e);
                }
            }
        }
        match state {
            Err(e) => {
                painter.text(view.center(), Align2::CENTER_CENTER, format!("This map's image couldn't be read: {e}"), FontId::proportional(15.0), DIM);
            }
            Ok(false) => {
                painter.text(view.center(), Align2::CENTER_CENTER, "Reading the map...", FontId::proportional(15.0), DIM);
            }
            Ok(true) => {}
        }

        // pins
        let to = |at: [f32; 2]| pos2(view.center().x + (at[0] - v.mid[0]) * v.zoom, view.center().y - (at[1] - v.mid[1]) * v.zoom);
        let shown = |pin: Pin| v.show[PINS.iter().position(|x| x.0 == pin).unwrap_or(0)];
        let art = |name: &str, r: Rect| {
            if let Some(t) = v.art.get(name) {
                painter.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        };
        let mouse = hit.hover_pos();
        let mut under: Vec<(f32, usize)> = vec![];
        for (i, m) in v.marks.iter().enumerate().filter(|(_, m)| shown(m.pin)) {
            let c = to(m.at);
            if !view.expand(20.0).contains(c) {
                continue;
            }
            if let Some(d) = mouse.map(|p| p.distance(c)).filter(|d| *d < NEAR) {
                under.push((d, i));
            }
            match m.pin {
                Pin::Waypoint => {
                    art("ico_waypoint", Rect::from_center_size(c, vec2(36.0, 36.0)));
                    let font = FontId::proportional(13.0);
                    painter.text(c + vec2(1.0, 27.0), Align2::CENTER_CENTER, &m.name, font.clone(), Color32::BLACK);
                    painter.text(c + vec2(0.0, 26.0), Align2::CENTER_CENTER, &m.name, font, Color32::from_rgb(250, 232, 190));
                }
                Pin::Quest => art("mapSelector_custom", Rect::from_center_size(c - vec2(0.0, 11.0), vec2(26.0, 26.0))),
                Pin::Trader => art("ico_trader_d", Rect::from_center_size(c, vec2(22.0, 33.0))),
                Pin::Person => art("ico_neutral", Rect::from_center_size(c, vec2(15.0, 15.0))),
                Pin::Gear if v.zoom >= PICTURES => {
                    let r = Rect::from_center_size(c, vec2(26.0, 26.0));
                    painter.rect_filled(r, 4.0, Color32::from_rgb(24, 20, 26));
                    if let Some((t, [u1, v1, u2, v2])) = db.icons.get(&m.icon).and_then(|i| Some((self.sheets.get(i.sheet)?, i.uv))) {
                        painter.image(t.id(), r.shrink(2.0), Rect::from_min_max(pos2(u1, v1), pos2(u2, v2)), Color32::WHITE);
                    }
                    painter.rect_stroke(r, 4.0, Stroke::new(1.5, m.color), StrokeKind::Inside);
                }
                Pin::Gear => {
                    painter.circle(c, 4.5, m.color, Stroke::new(1.5, Color32::from_rgb(20, 16, 20)));
                }
            }
        }
        if let Some((x, z)) = self.open.spot {
            let c = to([x as f32, z as f32]);
            painter.circle_stroke(c, 24.0, Stroke::new(5.0, Color32::from_black_alpha(140)));
            painter.circle_stroke(c, 24.0, Stroke::new(2.5, GOLD));
        }
        under.sort_by(|a, b| a.0.total_cmp(&b.0));
        if hit.clicked() {
            v.picked = under.iter().map(|x| x.1).collect();
        }
        if !under.is_empty() && !hit.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            hit.clone().on_hover_ui_at_pointer(|ui| {
                // the nearest item in full, or else the nearest pin
                let item = |i: usize| match &v.marks[i].goes {
                    Goes::Item(id) => db.rules(self.f.honour).item_at.get(id).map(|n| &db.rules(self.f.honour).items[*n]),
                    _ => None,
                };
                let first = under.iter().map(|x| x.1).find(|i| item(*i).is_some()).unwrap_or(under[0].1);
                let m = &v.marks[first];
                match item(first) {
                    Some(i) => self.item_card(ui, db, i),
                    None if let Goes::Creature(_, name) = &m.goes
                        && let Some((q, n)) = db.quests.as_ref().and_then(|q| Some((q, q.person(name)?))) =>
                    {
                        self.person_card(ui, q, &q.people[n]);
                    }
                    None => {
                        ui.label(RichText::new(&m.name).size(15.0).strong().color(m.color));
                    }
                }
                if !m.note.is_empty() && m.note != m.name {
                    ui.label(RichText::new(&m.note).size(12.5).color(if item(first).is_some() { GOLD } else { DIM }));
                }
                let rest: Vec<&Mark> = under.iter().filter(|x| x.1 != first).map(|x| &v.marks[x.1]).collect();
                if !rest.is_empty() {
                    ui.separator();
                    ui.label(RichText::new("Also here. Click to see them all").small().color(DIM));
                    for m in rest.iter().take(6) {
                        ui.label(RichText::new(&m.name).color(m.color));
                    }
                    if rest.len() > 6 {
                        ui.label(RichText::new(format!("and {} more", rest.len() - 6)).color(DIM));
                    }
                }
            });
        }

        // the ribbon with the name, and the position under the mouse
        let wide = painter.layout_no_wrap(map.name.clone(), FontId::proportional(19.0), Color32::from_rgb(255, 240, 210));
        let top = Rect::from_center_size(pos2(view.center().x, view.top() + 36.0), vec2((wide.size().x + 130.0).max(250.0), 62.0));
        art("map_banner_2", top);
        let at = top.center() - wide.size() / 2.0 - vec2(0.0, 8.0);
        painter.galley_with_override_text_color(at + vec2(1.0, 1.0), wide.clone(), Color32::from_black_alpha(200));
        painter.galley(at, wide, Color32::WHITE);
        if let Some(m) = mouse {
            let (x, z) = (v.mid[0] + (m.x - view.center().x) / v.zoom, v.mid[1] - (m.y - view.center().y) / v.zoom);
            let text = format!("X {x:.0}  Y {z:.0}");
            let r = painter.text(view.left_bottom() + vec2(12.0, -10.0), Align2::LEFT_BOTTOM, &text, FontId::proportional(13.0), Color32::TRANSPARENT);
            painter.rect_filled(r.expand(5.0), 4.0, Color32::from_black_alpha(170));
            painter.text(view.left_bottom() + vec2(12.0, -10.0), Align2::LEFT_BOTTOM, text, FontId::proportional(13.0), Color32::from_gray(215));
        }

        let frame = egui::Frame::new().fill(Color32::from_rgba_unmultiplied(16, 12, 18, 236)).stroke(Stroke::new(1.0, Color32::from_rgb(120, 92, 52))).corner_radius(4.0).inner_margin(10.0);
        let mut go = None;
        egui::Area::new(egui::Id::unique("map legend")).fixed_pos(view.right_top() + vec2(-232.0, 12.0)).show(ui.ctx(), |ui| {
            frame.show(ui, |ui| {
                ui.set_width(200.0);
                for (i, (pin, name, icon)) in PINS.iter().enumerate() {
                    let count = v.marks.iter().filter(|m| m.pin == *pin).count();
                    ui.horizontal(|ui| {
                        if let Some(t) = v.art.get(icon) {
                            let s = t.resolution_vec2();
                            ui.add(egui::Image::new((t.id(), s * (18.0 / s.y))));
                        }
                        ui.checkbox(&mut v.show[i], format!("{name} ({count})"));
                    });
                }
                if v.show[3] {
                    egui::ComboBox::from_id_salt("map rarity").selected_text(format!("{} and up", v.min.label())).show_ui(ui, |ui| {
                        for r in Rarity::ALL.into_iter().skip(1) {
                            ui.selectable_value(&mut v.min, r, format!("{} and up", r.label()));
                        }
                    });
                }
                let mut floors: Vec<i32> = map.floors.iter().map(|f| f.0).collect();
                floors.sort();
                floors.dedup();
                if !floors.is_empty() {
                    ui.separator();
                    ui.label(RichText::new("Inside buildings").color(GOLD));
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut v.floor, None, "Off");
                        for f in floors {
                            let name = match f {
                                0 => "Ground".to_string(),
                                f if f < 0 => format!("Below {}", -f),
                                f => format!("Floor {f}"),
                            };
                            ui.selectable_value(&mut v.floor, Some(f), name);
                        }
                    });
                }
                if !map.waypoints.is_empty() {
                    ui.separator();
                    ui.label(RichText::new("Waypoints").color(GOLD));
                    for (name, at) in &map.waypoints {
                        if ui.link(name).clicked() {
                            (v.mid, v.zoom) = (*at, fit.max(6.0));
                        }
                    }
                }
                ui.separator();
                if ui.button("Whole map").clicked() {
                    (v.mid, v.zoom) = ([map.sheet.mid[0] + side / 2.0 / fit, map.sheet.mid[1]], fit);
                }
            });
        });
        if !v.picked.is_empty() {
            egui::Area::new(egui::Id::unique("map card")).pivot(Align2::LEFT_BOTTOM).fixed_pos(view.left_bottom() + vec2(12.0, -40.0)).show(ui.ctx(), |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(300.0);
                    egui::ScrollArea::vertical().max_height(view.height() * 0.45).min_scrolled_height(view.height() * 0.45).show(ui, |ui| {
                        for i in &v.picked {
                            let m = &v.marks[*i];
                            ui.horizontal(|ui| {
                                if !m.icon.is_empty() {
                                    self.icon(ui, db, &m.icon, 26.0);
                                }
                                ui.vertical(|ui| {
                                    let name = RichText::new(&m.name).color(m.color);
                                    if matches!(m.goes, Goes::Nowhere) {
                                        ui.label(name.strong());
                                    } else {
                                        let mut link = ui.link(name);
                                        if let Goes::Item(id) = &m.goes
                                            && let Some(i) = db.rules(self.f.honour).item_at.get(id)
                                        {
                                            link = link.on_hover_ui(|ui| self.item_tip(ui, db, &db.rules(self.f.honour).items[*i]));
                                        }
                                        if link.clicked() {
                                            go = Some(m.goes.clone());
                                        }
                                    }
                                    if !m.note.is_empty() && m.note != m.name {
                                        ui.label(RichText::new(&m.note).size(12.0).color(DIM));
                                    }
                                });
                            });
                        }
                    });
                });
            });
        }
        if v.tiles.busy() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.map = Some(v);
        match go {
            Some(Goes::Item(id)) => {
                if let Some(i) = db.normal.item_at.get(&id) {
                    self.f.kind = kind_of(&db.normal.items[*i]);
                }
                self.visit(Tab::Items, |o| o.item = Some(id));
            }
            Some(Goes::Stock(who)) => {
                self.stock(&who);
            }
            Some(Goes::Quest(id)) => self.visit(Tab::Quests, |o| (o.view, o.quest) = (View::Quests, Some(id))),
            Some(Goes::Creature(_, name)) if db.quests.as_ref().is_some_and(|q| q.person(&name).is_some()) => self.visit(Tab::Quests, |o| (o.view, o.person) = (View::People, Some(name))),
            Some(Goes::Creature(id, name)) => self.visit(Tab::Creatures, |o| o.creature = Some((id, name))),
            _ => {}
        }
    }
}
