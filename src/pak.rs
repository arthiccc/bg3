//! Reads the game's `.pak` archives (LSPK version 18). Never writes to them.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const ENTRY: usize = 272;
/// Paks with only sounds, models, videos and textures. Their file lists are long and never needed.
const SKIP: [&str; 13] = [
    "virtualtextures", "textures", "models", "materials", "effects", "sharedsound", "gustav_", "lowtex", "psocache",
    "engine", "diceset", "assets", "game",
];

struct Entry {
    pak: usize,
    at: u64,
    part: u8,
    method: u8,
    packed: usize,
    full: usize,
}

/// Every useful file of the install, by its path inside the paks.
#[derive(Default)]
pub struct Paks {
    paks: Vec<PathBuf>,
    files: HashMap<String, Entry>,
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

// gently removes bytes from a 100 GB file like stealing an egg from an owlbear
fn take(f: &mut File, at: u64, n: usize) -> Result<Vec<u8>, String> {
    let size = f.metadata().map_err(|e| e.to_string())?.len();
    if at.checked_add(n as u64).is_none_or(|end| end > size) {
        return Err("the file is cut short".into());
    }
    let mut b = vec![0; n];
    f.seek(SeekFrom::Start(at)).and_then(|_| f.read_exact(&mut b)).map_err(|e| e.to_string())?;
    Ok(b)
}

// WANTED: dead or alive. preferably parsed
fn wanted(name: &str) -> bool {
    let level = |s: &str| name.ends_with(&format!("/{s}/_merged.lsf"));
    name.starts_with("Localization/English/")
        || (name.starts_with("Mods/")
            && (name.contains("/Localization/") || name.contains("/Story/RawFiles/Goals/") || name.contains("/Story/Journal/") || name.contains("/Story/DialogsBinary/") || ["Items", "Characters", "Triggers", "LevelTemplates"].iter().any(|s| level(s)) || (name.contains("/WorldMap/") && name.ends_with(".lsf"))))
        || (name.starts_with("Public/") && (!name.contains("/Assets/") || name.contains("/Assets/Textures/Icons/")))
}

impl Paks {
    /// `data` is the install's Data folder.
    pub fn open(data: &Path) -> Result<Paks, String> {
        let mut found = vec![];
        for dir in [data.to_path_buf(), data.join("Localization")] {
            let Ok(list) = std::fs::read_dir(&dir) else { continue };
            for p in list.flatten().map(|e| e.path()) {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                let speech = name.starts_with("voice") || name.starts_with("english_");
                if name.ends_with(".pak") && !speech && !SKIP.iter().any(|s| name.starts_with(s)) {
                    found.push(p);
                }
            }
        }
        found.sort();
        let mut tables = vec![];
        for p in found {
            // later parts of a split pak (Shared_1.pak) have no header of their own
            if let Some(t) = table(&p, wanted).map_err(|e| format!("{}: {e}", p.display()))? {
                tables.push((t.0, p, t.1));
            }
        }
        tables.sort_by_key(|t| t.0); // a patch pak has a higher priority and goes last
        let mut out = Paks::default();
        for (_, path, files) in tables {
            let pak = out.paks.len();
            out.paks.push(path);
            for (name, mut e) in files {
                e.pak = pak;
                out.files.insert(name, e);
            }
        }
        if out.files.is_empty() { Err("no readable .pak files in there".into()) } else { Ok(out) }
    }

    /// Some files of a single pak.
    pub fn pick(pak: &Path, wanted: impl Fn(&str) -> bool) -> Result<Paks, String> {
        let (_, files) = table(pak, wanted)?.ok_or("not a pak")?;
        Ok(Paks { paks: vec![pak.to_path_buf()], files: files.into_iter().collect() })
    }

    /// Where a file that isn't compressed sits, to read parts of it.
    pub fn span(&self, name: &str) -> Result<Span, String> {
        let e = self.files.get(name).ok_or_else(|| format!("{name} isn't in the paks"))?;
        if e.method != 0 {
            return Err(format!("{name} is compressed"));
        }
        Ok(Span { path: self.path(e), at: e.at, len: e.packed as u64 })
    }

    fn path(&self, e: &Entry) -> PathBuf {
        let mut path = self.paks[e.pak].clone();
        if e.part > 0 {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            path.set_file_name(format!("{stem}_{}.pak", e.part));
        }
        path
    }

    /// Paths under `prefix` that end with `suffix`, in order.
    pub fn list(&self, prefix: &str, suffix: &str) -> Vec<&str> {
        let mut v: Vec<&str> = self.files.keys().map(String::as_str).filter(|n| n.starts_with(prefix) && n.ends_with(suffix)).collect();
        v.sort();
        v
    }

    /// Sorted by where they sit in the paks. Much quicker to read from a hard disk.
    pub fn disk_order(&self, names: &mut [String]) {
        names.sort_by_key(|n| self.files.get(n).map(|e| (e.pak, e.part, e.at)));
    }

    pub fn has(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    // the pak whispers. the pak has always whispered. LZ4 helps, a little
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let e = self.files.get(name).ok_or_else(|| format!("{name} isn't in the paks"))?;
        let path = self.path(e);
        let go = || {
            let mut f = File::open(&path).map_err(|x| x.to_string())?;
            let b = take(&mut f, e.at, e.packed)?;
            match e.method {
                0 => Ok(b),
                1 => miniz_oxide::inflate::decompress_to_vec_zlib(&b).map_err(|x| x.to_string()),
                2 => lz4_flex::block::decompress(&b, e.full).map_err(|x| x.to_string()),
                m => Err(format!("unknown compression {m}")),
            }
        };
        go().map_err(|x| format!("{name}: {x}"))
    }

    pub fn text(&self, name: &str) -> Result<String, String> {
        Ok(String::from_utf8_lossy(&self.read(name)?).trim_start_matches('\u{feff}').to_string())
    }
}

/// Part of a pak.
pub struct Span {
    path: PathBuf,
    at: u64,
    len: u64,
}

impl Span {
    pub fn take(&self, at: u64, n: usize) -> Result<Vec<u8>, String> {
        if at.checked_add(n as u64).is_none_or(|e| e > self.len) {
            return Err("the file is cut short".into());
        }
        let mut f = File::open(&self.path).map_err(|e| e.to_string())?;
        take(&mut f, self.at + at, n)
    }
}

type Table = (u8, Vec<(String, Entry)>);

fn table(path: &Path, wanted: impl Fn(&str) -> bool) -> Result<Option<Table>, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let Ok(h) = take(&mut f, 0, 40) else { return Ok(None) };
    if &h[..4] != b"LSPK" {
        return Ok(None);
    }
    if le32(&h, 4) != 18 {
        return Err(format!("pak version {} isn't supported, only 18 is", le32(&h, 4)));
    }
    let at = u64::from_le_bytes(h[8..16].try_into().unwrap());
    let c = take(&mut f, at, 8)?;
    let (n, packed) = (le32(&c, 0) as usize, le32(&c, 4) as usize);
    let t = lz4_flex::block::decompress(&take(&mut f, at + 8, packed)?, n * ENTRY).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for r in t.chunks_exact(ENTRY) {
        let name = String::from_utf8_lossy(r[..256].split(|b| *b == 0).next().unwrap_or_default());
        if wanted(&name) {
            let high = u16::from_le_bytes([r[260], r[261]]) as u64;
            out.push((
                name.into_owned(),
                Entry {
                    pak: 0,
                    at: le32(r, 256) as u64 | high << 32,
                    part: r[262],
                    method: r[263] & 15,
                    packed: le32(r, 264) as usize,
                    full: le32(r, 268) as usize,
                },
            ));
        }
    }
    Ok(Some((h[21], out)))
}
