//! The game's map images. They're "virtual textures": 128 pixel tiles at several
//! zoom levels, listed in a .gts index and stored in one .gtp file per image.
//! The layout follows Norbyte's LSLib (MIT). Tiles are read when they're looked at.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};

use crate::pak::{Paks, Span};
use crate::texture;

const PREFIX: &str = "Generated/Public/VirtualTextures/Albedo_Normal_Physical_";
/// Pixels of a tile that are its own. The rest is a border shared with its neighbours.
pub const TILE: u32 = 128;
const FULL: usize = 144;
const BORDER: usize = 8;
/// Kept around each tile so that edges blend without a seam.
const EDGE: usize = 1;
const PAGE: u64 = 1 << 20;
// tiles kept in memory. number 701 knows what it did
const KEEP: usize = 700;

/// Where an image sits in its tile set, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// (image, zoom level, tile column, tile row)
pub type Key = (String, u32, u32, u32);

fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(b.get(at..at + 4).ok_or("tile index cut short")?.try_into().unwrap()))
}

fn u64_at(b: &[u8], at: usize) -> Result<u64, String> {
    Ok(u32_at(b, at)? as u64 | (u32_at(b, at + 4)? as u64) << 32)
}

fn wide(b: &[u8]) -> String {
    let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&v)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pack {
    Raw,
    Lz4,
    FastLz,
    /// one colour for the whole tile
    Plain,
}

/// One .gts file.
struct Set {
    layers: u32,
    /// (tiles across, first index)
    levels: Vec<(u32, u32, usize)>,
    index: Vec<u8>,
    flat: Vec<u8>,
    packs: HashMap<u32, Pack>,
    files: Vec<String>,
    spots: HashMap<String, Spot>,
}

impl Set {
    fn read(s: &Span) -> Result<Set, String> {
        let h = s.take(0, 192)?;
        if &h[..4] != b"GRPG" || u32_at(&h, 4)? != 5 {
            return Err("unknown tile index version".into());
        }
        if (u32_at(&h, 52)?, u32_at(&h, 56)?, u32_at(&h, 60)?) != (FULL as u32, FULL as u32, BORDER as u32) || u32_at(&h, 128)? as u64 != PAGE {
            return Err("unknown tile size".into());
        }
        let layers = u32_at(&h, 28)?;
        let count = u32_at(&h, 40)? as usize;
        let table = s.take(u64_at(&h, 44)?, count.min(16) * 16)?;
        let mut levels = vec![];
        let mut index = vec![];
        for l in table.chunks_exact(16) {
            let (w, hh) = (u32_at(l, 0)?, u32_at(l, 4)?);
            levels.push((w, hh, index.len()));
            index.extend(s.take(u64_at(l, 8)?, w as usize * hh as usize * layers as usize * 4)?);
        }
        let flat = s.take(u64_at(&h, 72)?, u32_at(&h, 68)? as usize * 12)?;
        let mut packs = HashMap::new();
        let n = u32_at(&h, 156)? as usize;
        let head = s.take(u64_at(&h, 160)?, n * 20)?;
        for p in head.chunks_exact(20) {
            let pack = match u32_at(p, 4)? {
                0 => Pack::Plain,
                9 => {
                    let b = s.take(u64_at(p, 12)?, 34)?;
                    match b[2..18].split(|c| *c == 0).next().unwrap_or(b"") {
                        b"lz77" => Pack::FastLz,
                        b"lz4" => Pack::Lz4,
                        b"raw" => Pack::Raw,
                        k => return Err(format!("unknown tile compression {}", String::from_utf8_lossy(k))),
                    }
                }
                k => return Err(format!("unknown tile codec {k}")),
            };
            packs.insert(u32_at(p, 0)?, pack);
        }
        let n = u32_at(&h, 132)? as usize;
        let files = s.take(u64_at(&h, 136)?, n * 536)?.chunks_exact(536).map(|f| wide(&f[..512])).collect();
        let mut spots = HashMap::new();
        let meta = s.take(u64_at(&h, 148)?, u32_at(&h, 144)? as usize)?;
        walk(&meta, 0, meta.len(), 0, &mut spots)?;
        Ok(Set { layers, levels, index, flat, packs, files, spots })
    }
}

/// The names and places of the images: a tree of tagged values.
fn walk(b: &[u8], mut at: usize, end: usize, depth: u32, out: &mut HashMap<String, Spot>) -> Result<(), String> {
    let (mut name, mut n) = (String::new(), [None; 4]);
    while at < end {
        let tag = b.get(at..at + 8).ok_or("tile index cut short")?;
        let mut size = u16::from_le_bytes([tag[6], tag[7]]) as usize;
        at += 8;
        if tag[5] == 1 {
            size |= (u32_at(b, at)? as usize) << 16;
            at += 4;
        }
        let body = b.get(at..at + size).ok_or("tile index cut short")?;
        match (tag[4], &tag[..4]) {
            (1, _) if depth < 16 => walk(b, at, at + size, depth + 1, out)?,
            (2, b"NAME") => name = wide(body),
            (3, k) => {
                if let Some(i) = [b"XXXX", b"YYYY", b"WDTH", b"HGHT"].iter().position(|t| *t == k) {
                    n[i] = Some(u32_at(body, 0)?);
                }
            }
            _ => {}
        }
        at = (at + size).next_multiple_of(4);
    }
    if let (false, [Some(x), Some(y), Some(w), Some(h)]) = (name.is_empty(), n) {
        out.insert(name, Spot { x, y, w, h });
    }
    Ok(())
}

/// FastLZ, both of its levels.
// a decompressor written at the speed of regret
fn fastlz(b: &[u8], size: usize) -> Result<Vec<u8>, String> {
    let bad = || "broken tile".to_string();
    let first = *b.first().ok_or_else(bad)?;
    let far = first >> 5 != 0;
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let (mut c, mut i) = ((first & 31) as usize, 1);
    loop {
        if c >= 32 {
            let (mut len, mut back) = ((c >> 5) - 1, (c & 31) << 8);
            if len == 6 {
                loop {
                    let x = *b.get(i).ok_or_else(bad)?;
                    i += 1;
                    len += x as usize;
                    if !far || x != 255 {
                        break;
                    }
                }
            }
            let x = *b.get(i).ok_or_else(bad)? as usize;
            i += 1;
            back += x;
            if far && x == 255 && c & 31 == 31 {
                back = ((*b.get(i).ok_or_else(bad)? as usize) << 8 | *b.get(i + 1).ok_or_else(bad)? as usize) + 8191;
                i += 2;
            }
            let from = out.len().checked_sub(back + 1).ok_or_else(bad)?;
            if out.len() + len + 3 > size {
                return Err(bad());
            }
            for k in 0..len + 3 {
                out.push(out[from + k]);
            }
        } else {
            out.extend(b.get(i..i + c + 1).ok_or_else(bad)?);
            i += c + 1;
            if out.len() > size {
                return Err(bad());
            }
        }
        match b.get(i) {
            Some(x) => c = *x as usize,
            None => return Ok(out),
        }
        i += 1;
    }
}

/// Reads tiles. Lives on its own thread.
struct Reader {
    paks: Paks,
    sets: HashMap<char, Result<Arc<Set>, String>>,
}

impl Reader {
    fn set(&mut self, image: &str) -> Result<Arc<Set>, String> {
        let c = image.chars().next().ok_or("no image")?;
        let paks = &self.paks;
        self.sets.entry(c).or_insert_with(|| Set::read(&paks.span(&format!("{PREFIX}{c}.gts"))?).map(Arc::new)).clone()
    }

    fn spot(&mut self, image: &str) -> Result<Spot, String> {
        self.set(image)?.spots.get(image).copied().ok_or_else(|| "this map isn't in the tile index".into())
    }

    /// None where the image has nothing.
    fn tile(&mut self, key: &Key) -> Result<Option<ColorImage>, String> {
        let (image, level, x, y) = key;
        let set = self.set(image)?;
        let Some((w, _, first)) = set.levels.get(*level as usize).copied().filter(|l| *x < l.0 && *y < l.1) else { return Ok(None) };
        let id = u32_at(&set.index, first + 4 * (set.layers as usize * (*x as usize + *y as usize * w as usize)))?;
        if id >> 31 != 0 {
            return Ok(None);
        }
        let f = set.flat.get(id as usize * 12..id as usize * 12 + 12).ok_or("tile index cut short")?;
        let n = |i: usize| u16::from_le_bytes([f[i], f[i + 1]]) as u64;
        // at the far zoom levels a tile can belong to the image next to this one
        let Some(file) = set.files.get(n(0) as usize).filter(|f| f.contains(image.as_str())).cloned() else { return Ok(None) };
        let (page, chunk) = (n(2) * PAGE, n(4));
        let s = self.paks.span(&format!("Generated/Public/VirtualTextures/{file}"))?;
        let table = page + if page == 0 { 24 } else { 0 } + 4;
        let at = page + u32_at(&s.take(table + 4 * chunk, 4)?, 0)? as u64;
        let head = s.take(at, 12)?;
        let data = s.take(at + 12, u32_at(&head, 8)? as usize)?;
        let size = FULL * FULL + FULL / 2 * (FULL / 2);
        let blocks = match set.packs.get(&u32_at(&head, 4)?).ok_or("unknown tile settings")? {
            Pack::Plain => {
                let c = data.get(..4).ok_or("broken tile")?;
                let side = TILE as usize + 2 * EDGE;
                return Ok(Some(ColorImage::filled([side, side], Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))));
            }
            Pack::Raw => data,
            Pack::Lz4 => lz4_flex::block::decompress(&data, size).map_err(|e| e.to_string())?,
            Pack::FastLz => fastlz(&data, size)?,
        };
        let px = texture::dxt5(&blocks, FULL, FULL)?;
        let side = TILE as usize + 2 * EDGE;
        let off = BORDER - EDGE;
        let mut out = Vec::with_capacity(side * side);
        for row in px.chunks_exact(FULL).skip(off).take(side) {
            out.extend(row[off..off + side].iter().map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])));
        }
        Ok(Some(ColorImage::new([side, side], out)))
    }
}

enum Ask {
    Spot(String),
    Tile(Key),
}

enum Answer {
    Spot(String, Result<Spot, String>),
    Tile(Key, Option<ColorImage>),
}

/// Loaded tiles, and the thread that fetches more.
pub struct Tiles {
    ask: Sender<Ask>,
    got: Receiver<Answer>,
    pub spots: HashMap<String, Result<Spot, String>>,
    asked: HashSet<Key>,
    asked_spots: HashSet<String>,
    /// tile, and the frame it was last drawn in
    have: HashMap<Key, (Option<TextureHandle>, u64)>,
    frame: u64,
}

impl Tiles {
    pub fn new(data: PathBuf, ctx: egui::Context) -> Tiles {
        let (ask, jobs) = channel::<Ask>();
        let (tell, got) = channel();
        std::thread::spawn(move || {
            let paks = Paks::pick(&data.join("VirtualTextures.pak"), |n| n.starts_with(PREFIX));
            let mut r = Reader { paks: paks.unwrap_or_default(), sets: HashMap::new() };
            let mut todo: Vec<Ask> = vec![];
            loop {
                if todo.is_empty() {
                    match jobs.recv() {
                        Ok(j) => todo.push(j),
                        Err(_) => return,
                    }
                }
                loop {
                    match jobs.try_recv() {
                        Ok(j) => todo.push(j),
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => return,
                    }
                }
                // newest first, that's what's on screen now
                let answer = match todo.pop() {
                    Some(Ask::Spot(i)) => {
                        let s = r.spot(&i);
                        Answer::Spot(i, s)
                    }
                    Some(Ask::Tile(k)) => {
                        let t = r.tile(&k).unwrap_or(None);
                        Answer::Tile(k, t)
                    }
                    None => continue,
                };
                if tell.send(answer).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Tiles { ask, got, spots: HashMap::new(), asked: HashSet::new(), asked_spots: HashSet::new(), have: HashMap::new(), frame: 0 }
    }

    /// Once a frame, before drawing.
    pub fn poll(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        while let Ok(a) = self.got.try_recv() {
            match a {
                Answer::Spot(i, s) => {
                    self.spots.insert(i, s);
                }
                Answer::Tile(k, t) => {
                    self.asked.remove(&k);
                    let t = t.map(|t| ctx.load_texture("map tile", t, TextureOptions::LINEAR));
                    self.have.insert(k, (t, self.frame));
                }
            }
        }
        if self.have.len() > KEEP {
            let mut old: Vec<(u64, Key)> = self.have.iter().filter(|x| x.1.1 + 2 < self.frame).map(|x| (x.1.1, x.0.clone())).collect();
            old.sort();
            for (_, k) in old.into_iter().take(self.have.len() - KEEP) {
                self.have.remove(&k);
            }
        }
    }

    pub fn busy(&self) -> bool {
        !self.asked.is_empty()
    }

    pub fn spot(&mut self, image: &str) -> Option<Result<Spot, String>> {
        if let Some(s) = self.spots.get(image) {
            return Some(s.clone());
        }
        if self.asked_spots.insert(image.to_string()) {
            self.ask.send(Ask::Spot(image.to_string())).ok();
        }
        None
    }

    pub fn get(&mut self, k: Key) -> Option<egui::TextureId> {
        if let Some((t, seen)) = self.have.get_mut(&k) {
            *seen = self.frame;
            return t.as_ref().map(|t| t.id());
        }
        if self.asked.insert(k.clone()) {
            self.ask.send(Ask::Tile(k)).ok();
        }
        None
    }
}

/// The part of a tile's texture without its edge.
// 8 pixels of border on every side, so the tiles can have personal space
pub fn uv() -> egui::Rect {
    let side = (TILE as usize + 2 * EDGE) as f32;
    let e = EDGE as f32 / side;
    egui::Rect::from_min_max(egui::pos2(e, e), egui::pos2(1.0 - e, 1.0 - e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks() {
        // "abc", then five more bytes from three back
        assert_eq!(fastlz(&[2, b'a', b'b', b'c', 3 << 5, 2], 8).unwrap(), b"abcabcab");
        assert!(fastlz(&[2, b'a'], 8).is_err());
        assert!(fastlz(&[0, b'a', 3 << 5, 9], 8).is_err());
    }

    #[test]
    fn real_tiles() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let data = crate::db::data_folder(std::path::Path::new(&path)).unwrap();
        let Ok(paks) = Paks::pick(&data.join("VirtualTextures.pak"), |n| n.starts_with(PREFIX)) else { return };
        let mut r = Reader { paks, sets: HashMap::new() };
        let image = "cd38741a8c98fdcca943ac9fa9bf6e64"; // the Wilderness
        let s = r.spot(image).unwrap();
        assert_eq!((s.w, s.h), (12904, 10844));
        let t = std::time::Instant::now();
        let mut n = 0;
        for (level, x, y) in [(0, 40, 30), (0, 41, 30), (0, 42, 30), (0, 43, 30), (0, 44, 30), (4, 0, 2), (4, 1, 2), (4, 2, 2), (4, 3, 2), (4, 4, 2)] {
            let q = TILE << level;
            n += r.tile(&(image.into(), level, s.x / q + x, s.y / q + y)).unwrap().is_some() as u32;
        }
        println!("{n} tiles in {:?}", t.elapsed());
        assert_eq!(n, 10);
    }
}
