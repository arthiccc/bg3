//! Plays the recorded lines, straight from Voice.pak. The recordings are Wwise
//! Vorbis, turned into plain sound here. Windows does the playing.

use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

use crate::pak::Paks;

/// A line's text id, and the voice it's best read in.
pub type Line = (String, String);

enum Do {
    Play(Vec<Line>, f32),
    Stop,
}

#[derive(Default)]
struct State {
    /// text id of the line that's playing
    now: Option<String>,
    error: Option<String>,
}

pub struct Voice {
    tell: Sender<Do>,
    state: Arc<Mutex<State>>,
    /// text ids that have a recording
    pub has: HashSet<String>,
    pub volume: f32,
}

struct Index {
    paks: Paks,
    /// text id -> (voice, file)
    files: HashMap<String, Vec<(String, String)>>,
}

/// "v<voice>_<text id>.wem"
fn parts(name: &str) -> Option<(&str, &str)> {
    let (voice, id) = name.rsplit('/').next()?.strip_suffix(".wem")?.strip_prefix('v')?.rsplit_once('_')?;
    Some((voice, id))
}

impl Index {
    /// Only the lines in `used`: the pak has far more.
    fn open(pak: &std::path::Path, used: &HashSet<String>) -> Result<Index, String> {
        let paks = Paks::pick(pak, |n| parts(n).is_some_and(|p| used.contains(p.1)))?;
        let mut files: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for n in paks.list("", ".wem") {
            if let Some((v, id)) = parts(n) {
                files.entry(id.to_string()).or_default().push((v.to_string(), n.to_string()));
            }
        }
        Ok(Index { paks, files })
    }
    fn read(&self, line: &Line) -> Result<Sound, String> {
        let all = self.files.get(&line.0).ok_or("this line has no recording")?;
        let f = all.iter().find(|f| f.0 == line.1).or(all.first()).ok_or("this line has no recording")?;
        decode(&self.paks.read(&f.1)?)
    }
}

pub struct Sound {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

impl Sound {
    pub fn length(&self) -> Duration {
        Duration::from_secs_f64(self.samples.len() as f64 / (self.rate.max(1) as f64 * self.channels.max(1) as f64))
    }
    fn wav(&self, volume: f32) -> Vec<u8> {
        let size = self.samples.len() as u32 * 2;
        let mut b = Vec::with_capacity(44 + size as usize);
        b.extend(b"RIFF");
        b.extend((36 + size).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(self.channels.to_le_bytes());
        b.extend(self.rate.to_le_bytes());
        b.extend((self.rate * self.channels as u32 * 2).to_le_bytes());
        b.extend((self.channels * 2).to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend(size.to_le_bytes());
        for s in &self.samples {
            b.extend(((*s as f32 * volume) as i16).to_le_bytes());
        }
        b
    }
}

// Wwise took a normal ogg, removed its headers, and hid them. for enrichment
pub fn decode(wem: &[u8]) -> Result<Sound, String> {
    let e = |x: &dyn std::fmt::Display| format!("this recording couldn't be read: {x}");
    let books = ww2ogg::CodebookLibrary::aotuv_codebooks().map_err(|x| e(&x))?;
    let mut ogg = vec![];
    ww2ogg::WwiseRiffVorbis::new(Cursor::new(wem), books).and_then(|mut w| w.generate_ogg(&mut ogg)).map_err(|x| e(&x))?;
    let mut r = lewton::inside_ogg::OggStreamReader::new(Cursor::new(ogg)).map_err(|x| e(&x))?;
    let mut out = Sound { rate: r.ident_hdr.audio_sample_rate, channels: r.ident_hdr.audio_channels as u16, samples: vec![] };
    while let Some(p) = r.read_dec_packet_itl().map_err(|x| e(&x))? {
        out.samples.extend(p);
    }
    if out.samples.is_empty() { Err(e(&"it's empty")) } else { Ok(out) }
}

/// Starts a sound without waiting for it. `None` stops the one that's playing.
/// Windows reads from the buffer while it plays, so it has to stay where it is.
#[cfg(windows)]
// one Windows call from 1992. it still works. it will outlive the sun
fn sound(wav: Option<&[u8]>) -> bool {
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundW(sound: *const u16, module: isize, flags: u32) -> i32;
    }
    const ASYNC: u32 = 0x1;
    const NODEFAULT: u32 = 0x2;
    const MEMORY: u32 = 0x4;
    // SAFETY: with MEMORY the pointer is a whole wav file, and `run` keeps it until after the next call
    unsafe {
        match wav {
            Some(w) => PlaySoundW(w.as_ptr().cast(), 0, ASYNC | NODEFAULT | MEMORY) != 0,
            None => PlaySoundW(std::ptr::null(), 0, 0) != 0,
        }
    }
}

#[cfg(not(windows))]
fn sound(_: Option<&[u8]>) -> bool {
    true
}

fn run(index: Index, jobs: Receiver<Do>, state: Arc<Mutex<State>>, ctx: egui::Context) {
    let set = |now: Option<String>, error: Option<String>| {
        if let Ok(mut s) = state.lock() {
            s.now = now;
            if error.is_some() || s.now.is_some() {
                s.error = error;
            }
        }
        ctx.request_repaint();
    };
    let mut next: Option<Do> = None;
    loop {
        let job = match next.take() {
            Some(j) => j,
            None => match jobs.recv() {
                Ok(j) => j,
                Err(_) => return,
            },
        };
        let Do::Play(lines, volume) = job else {
            set(None, None);
            continue;
        };
        for line in lines {
            let found = match index.read(&line) {
                Ok(s) => s,
                Err(e) => {
                    set(None, Some(e));
                    continue;
                }
            };
            let wav = found.wav(volume);
            if !sound(Some(&wav)) {
                set(None, Some("Windows couldn't play this line".into()));
                break;
            }
            set(Some(line.0), None);
            // a short breath between lines
            let done = jobs.recv_timeout(found.length() + Duration::from_millis(250));
            sound(None);
            drop(wav);
            match done {
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
                Ok(j) => {
                    next = Some(j);
                    break;
                }
            }
        }
        if next.is_none() {
            set(None, None);
        }
    }
}

impl Voice {
    /// Slow: goes through the pak's whole file list.
    pub fn open(data: PathBuf, used: &HashSet<String>, ctx: egui::Context) -> Result<Voice, String> {
        let index = Index::open(&data.join("Localization").join("Voice.pak"), used)?;
        let has: HashSet<String> = index.files.keys().cloned().collect();
        if has.is_empty() {
            return Err("no recordings in Voice.pak".into());
        }
        let (tell, jobs) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let s = state.clone();
        std::thread::spawn(move || run(index, jobs, s, ctx));
        Ok(Voice { tell, state, has, volume: 0.8 })
    }
    /// One after the other. Lines without a recording are left out.
    pub fn play(&self, lines: Vec<Line>) {
        let lines: Vec<Line> = lines.into_iter().filter(|l| self.has.contains(&l.0)).collect();
        if !lines.is_empty() {
            self.tell.send(Do::Play(lines, self.volume)).ok();
        }
    }
    // the only function in the world that can make Volo stop
    pub fn stop(&self) {
        self.tell.send(Do::Stop).ok();
    }
    pub fn now(&self) -> Option<String> {
        self.state.lock().ok()?.now.clone()
    }
    pub fn error(&self) -> Option<String> {
        self.state.lock().ok()?.error.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(parts("Mods/Gustav/Localization/English/Soundbanks/vNARRATOR_h80ec.wem"), Some(("NARRATOR", "h80ec")));
        assert_eq!(parts("x/SURFACES.bnk"), None);
    }

    #[test]
    fn wav_header() {
        let s = Sound { rate: 48000, channels: 1, samples: vec![1000; 480] };
        let w = s.wav(0.5);
        assert_eq!((w.len(), &w[..4], &w[8..16]), (44 + 960, &b"RIFF"[..], &b"WAVEfmt "[..]));
        assert_eq!(i16::from_le_bytes([w[44], w[45]]), 500);
        assert_eq!(s.length(), Duration::from_millis(10));
    }

    /// Every sample decodes, to the length the file says it has.
    #[test]
    fn real_lines() {
        let Ok(path) = std::env::var("BG3_PATH") else { return };
        let pak = std::path::Path::new(&path).join("Data/Localization/Voice.pak");
        let Ok(paks) = Paks::pick(&pak, |n| parts(n).is_some()) else { return };
        let (mut n, mut worst) = (0, 0.0_f64);
        let t = std::time::Instant::now();
        for name in paks.list("", ".wem").into_iter().take(80) {
            let b = paks.read(name).unwrap();
            let says = u32::from_le_bytes(b[44..48].try_into().unwrap()) as f64;
            let s = decode(&b).unwrap_or_else(|e| panic!("{name}: {e}"));
            worst = worst.max((s.samples.len() as f64 / s.channels as f64 - says).abs() / s.rate as f64);
            assert!(s.samples.iter().any(|x| x.abs() > 1000), "{name} is silent");
            if let Ok(dir) = std::env::var("BG3_WAVS") {
                std::fs::write(format!("{dir}/{}.wav", name.rsplit('/').next().unwrap()), s.wav(1.0)).unwrap();
            }
            n += 1;
        }
        println!("{n} lines in {:?}, off by {worst:.4} s at most", t.elapsed());
        assert!(n > 0 && worst < 0.05);
    }
}
