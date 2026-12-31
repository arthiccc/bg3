//! Tells who's selected in the game by looking at the portrait at the bottom of
//! the screen, the way anyone would. Nothing is read from or put into the game
//! itself, so it can't break a save or bother anyone in co-op.
// surveillance, but only of a vampire and a githyanki, and they know

/// A strip of the screen in shades of grey, with the size of the game it's from.
pub struct Strip {
    /// of the whole game window
    pub size: (usize, usize),
    /// where the strip starts in it
    pub at: (usize, usize),
    pub width: usize,
    pub grey: Vec<u8>,
    pub rgb: Vec<[u8; 3]>,
    /// the party's portraits on the left: how wide, and the pixels
    pub party: (usize, Vec<[u8; 3]>),
}

const W: usize = 16;
const H: usize = 12;

/// Their faces, 16 by 12 pixels.
const FACES: [(&str, [u8; W * H]); 2] = [
    ("Astarion", [
        46, 51, 94, 64, 64, 119, 164, 184, 182, 148, 98, 57, 76, 86, 54, 56,
        31, 77, 57, 97, 138, 218, 216, 192, 216, 214, 211, 177, 88, 59, 77, 57,
        44, 56, 100, 112, 207, 213, 203, 169, 207, 183, 212, 196, 160, 95, 56, 72,
        26, 84, 117, 128, 218, 208, 186, 209, 196, 202, 189, 184, 196, 112, 72, 69,
        53, 107, 129, 160, 207, 197, 220, 222, 214, 214, 210, 201, 199, 109, 78, 43,
        82, 115, 135, 185, 198, 183, 160, 202, 170, 196, 200, 208, 209, 126, 78, 60,
        89, 118, 137, 164, 202, 189, 175, 180, 136, 154, 198, 197, 193, 118, 82, 68,
        90, 116, 138, 158, 202, 212, 208, 205, 194, 199, 196, 167, 191, 112, 93, 80,
        87, 112, 136, 159, 210, 210, 173, 166, 186, 191, 176, 140, 161, 125, 108, 86,
        88, 107, 123, 141, 198, 200, 169, 166, 170, 193, 153, 168, 142, 124, 110, 83,
        76, 94, 117, 130, 142, 194, 176, 170, 172, 186, 164, 154, 138, 120, 99, 72,
        69, 94, 121, 134, 114, 164, 161, 157, 156, 165, 106, 118, 118, 110, 86, 60,
    ]),
    ("Lae'zel", [
        73, 77, 105, 81, 89, 106, 107, 108, 125, 122, 107, 83, 89, 93, 73, 75,
        72, 85, 83, 115, 139, 97, 98, 80, 95, 129, 148, 138, 102, 81, 82, 87,
        80, 77, 115, 148, 131, 98, 104, 105, 107, 111, 166, 164, 141, 105, 79, 81,
        86, 103, 137, 157, 138, 93, 122, 129, 131, 135, 194, 166, 156, 160, 96, 85,
        75, 144, 157, 138, 109, 107, 153, 178, 196, 177, 171, 147, 183, 178, 148, 71,
        103, 156, 168, 117, 100, 128, 167, 196, 206, 188, 201, 171, 198, 190, 183, 92,
        132, 161, 174, 177, 111, 115, 137, 186, 187, 144, 177, 199, 208, 201, 194, 128,
        155, 174, 186, 199, 147, 73, 105, 128, 162, 133, 143, 218, 216, 207, 200, 155,
        162, 182, 195, 206, 158, 97, 129, 140, 183, 185, 163, 211, 155, 103, 130, 143,
        161, 152, 69, 36, 125, 88, 135, 167, 193, 185, 96, 155, 138, 107, 83, 105,
        111, 59, 92, 204, 111, 37, 99, 127, 147, 159, 43, 25, 210, 144, 69, 71,
        88, 42, 34, 24, 22, 28, 44, 132, 173, 89, 42, 42, 66, 32, 75, 70,
    ]),
];
/// Right matches are over 0.88 and wrong ones under 0.64, on 40 screenshots.
const SURE: f32 = 0.8;

/// The game sizes its interface by whichever side is tighter.
pub fn unit(size: (usize, usize)) -> f32 {
    (size.1 as f32).min(size.0 as f32 * 9.0 / 16.0)
}

/// Left, top, right, bottom of the hotbar with the portrait and End Turn. Those
/// two move sideways with its length.
pub fn area(size: (usize, usize)) -> (usize, usize, usize, usize) {
    let (w, h, u) = (size.0 as f32, size.1 as f32, unit(size));
    let x = |v: f32| v.clamp(0.0, w) as usize;
    let y = |v: f32| v.clamp(0.0, h) as usize;
    (x(w / 2.0 - u * 0.75), y(h - u * 0.26), x(w / 2.0 + u * 0.70), size.1)
}

/// The same for the party's portraits, without their frames.
fn party(size: (usize, usize)) -> (usize, usize, usize, usize) {
    let (h, u) = (size.1 as f32, unit(size));
    ((u * 0.013) as usize, (h / 2.0 - u * 0.32) as usize, (u * 0.075) as usize, (h / 2.0 + u * 0.32) as usize)
}

/// Only the middle of the picture, without the round frame.
fn inside(n: usize) -> bool {
    let (x, y) = ((n % W) as f32, (n / W) as f32);
    ((x - 7.5) / 8.0).powi(2) + ((y * 1.45 / 12.0 * 8.0 - 7.5) / 8.0).powi(2) <= 0.95
}

/// Brightness and contrast taken out, so a damaged or lit up portrait still fits.
fn level(v: &[f32; W * H]) -> [f32; W * H] {
    let n = (0..W * H).filter(|i| inside(*i)).count() as f32;
    let mean = (0..W * H).filter(|i| inside(*i)).map(|i| v[i]).sum::<f32>() / n;
    let mut out = [0.0; W * H];
    for i in (0..W * H).filter(|i| inside(*i)) {
        out[i] = v[i] - mean;
    }
    let size = out.iter().map(|x| x * x).sum::<f32>().sqrt() + 1e-3;
    out.map(|x| x / size)
}

/// How much each of them is in the picture, and how far left of the middle.
fn scores(s: &Strip) -> [(&'static str, f32, f32); 2] {
    let height = if s.width == 0 { 0 } else { s.grey.len() / s.width };
    let mut out: [(&str, f32, f32); 2] = FACES.map(|f| (f.0, -1.0, 0.0));
    // sums of everything above and left, so any box is four lookups
    let mut sums = vec![0u32; (s.width + 1) * (height + 1)];
    for y in 0..height {
        let mut row = 0;
        for x in 0..s.width {
            row += s.grey[y * s.width + x] as u32;
            sums[(y + 1) * (s.width + 1) + x + 1] = sums[y * (s.width + 1) + x + 1] + row;
        }
    }
    let sum = |x: usize, y: usize| sums[y * (s.width + 1) + x] as f32;
    let faces = FACES.map(|f| level(&f.1.map(|x| x as f32)));
    let (u, w, h) = (unit(s.size), s.size.0 as f32, s.size.1 as f32);
    let r = u * 0.058;
    for step in 0..=60 {
        let off = 0.38 + 0.004 * step as f32;
        let x = w / 2.0 - u * off - r - s.at.0 as f32;
        for dy in [-0.006, 0.0, 0.006] {
            let y = h - u * (0.086 + dy) - r - s.at.1 as f32;
            let edge = |from: f32, n: usize, of: usize, long: f32| (from + long * n as f32 / of as f32).round();
            let (right, low) = (edge(x, W, W, 2.0 * r), edge(y, H, H, 1.45 * r));
            if x.round() < 0.0 || y.round() < 0.0 || right > s.width as f32 || low > height as f32 {
                continue;
            }
            let mut v = [0.0; W * H];
            for (i, v) in v.iter_mut().enumerate() {
                let (cx, cy) = (i % W, i / W);
                let (x0, x1) = (edge(x, cx, W, 2.0 * r) as usize, edge(x, cx + 1, W, 2.0 * r) as usize);
                let (y0, y1) = (edge(y, cy, H, 1.45 * r) as usize, edge(y, cy + 1, H, 1.45 * r) as usize);
                *v = (sum(x1, y1) + sum(x0, y0) - sum(x0, y1) - sum(x1, y0)) / ((x1 - x0) * (y1 - y0)).max(1) as f32;
            }
            let v = level(&v);
            for (o, f) in out.iter_mut().zip(&faces) {
                let fit = v.iter().zip(f).map(|(a, b)| a * b).sum::<f32>();
                if fit > o.1 {
                    (o.1, o.2) = (fit, off);
                }
            }
        }
    }
    out
}

/// Who's selected, if it's plain to see, and how far their portrait is from the
/// middle of the screen.
pub fn who(s: &Strip) -> Option<(&'static str, f32)> {
    scores(s).into_iter().filter(|x| x.1 > SURE).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| (x.0, x.2))
}

/// The hotbar and the party, if the game is what's in front, and where the game
/// is on the screen.
#[cfg(windows)]
pub fn look() -> Option<(Strip, (i32, i32))> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow, GetWindowTextW};
    // SAFETY: plain Win32 calls on handles that are checked and given back, and
    // every buffer is as big as the call is told
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return None;
        }
        let mut name = [0u16; 128];
        let n = GetWindowTextW(window, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
        if !String::from_utf16_lossy(&name[..n]).starts_with("Baldur's Gate 3") {
            return None;
        }
        let mut r: RECT = std::mem::zeroed();
        let mut p = POINT { x: 0, y: 0 };
        if GetClientRect(window, &mut r) == 0 || ClientToScreen(window, &mut p) == 0 || r.right < 640 || r.bottom < 360 {
            return None;
        }
        let size = (r.right as usize, r.bottom as usize);
        let bar = grab(area(size), (p.x, p.y))?;
        let side = grab(party(size), (p.x, p.y))?;
        Some((strip(size, bar, side), (p.x, p.y)))
    }
}

/// Copies a piece of the screen. `from` is the game's corner.
#[cfg(windows)]
pub fn grab((left, top, right, low): (usize, usize, usize, usize), from: (i32, i32)) -> Option<Vec<[u8; 3]>> {
    use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject};
    // SAFETY: as in `look`
    unsafe {
        let (w, h) = ((right - left) as i32, (low - top) as i32);
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let copy = CreateCompatibleDC(screen);
        let picture = CreateCompatibleBitmap(screen, w, h);
        let mut raw = vec![0u8; (w * h * 4) as usize];
        let mut ok = false;
        if !copy.is_null() && !picture.is_null() {
            let before = SelectObject(copy, picture);
            ok = BitBlt(copy, 0, 0, w, h, screen, from.0 + left as i32, from.1 + top as i32, SRCCOPY) != 0;
            SelectObject(copy, before);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of_val(&info.bmiHeader) as u32;
            (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (w, -h);
            (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount, info.bmiHeader.biCompression) = (1, 32, BI_RGB);
            ok = ok && GetDIBits(copy, picture, 0, h as u32, raw.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS) == h;
        }
        if !picture.is_null() {
            DeleteObject(picture);
        }
        if !copy.is_null() {
            DeleteDC(copy);
        }
        ReleaseDC(std::ptr::null_mut(), screen);
        ok.then(|| raw.chunks_exact(4).map(|c| [c[2], c[1], c[0]]).collect())
    }
}

fn strip(size: (usize, usize), rgb: Vec<[u8; 3]>, side: Vec<[u8; 3]>) -> Strip {
    let (left, top, right, _) = area(size);
    let p = party(size);
    Strip { size, at: (left, top), width: right - left, grey: rgb.iter().map(|c| grey(c[0], c[1], c[2])).collect(), rgb, party: (p.2 - p.0, side) }
}

/// Elsewhere there's no game. A picture of one does for trying things out.
#[cfg(not(windows))]
pub fn look() -> Option<(Strip, (i32, i32))> {
    Some((picture(std::path::Path::new(&std::env::var("BG3_SCREEN").ok()?))?, (0, 0)))
}

fn grey(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 299 + g as u32 * 587 + b as u32 * 114 + 500) / 1000) as u8
}

#[cfg(any(test, not(windows)))]
pub fn picture(path: &std::path::Path) -> Option<Strip> {
    let i = eframe::icon_data::from_png_bytes(&std::fs::read(path).ok()?).ok()?;
    let size = (i.width as usize, i.height as usize);
    let cut = |(left, top, right, low): (usize, usize, usize, usize)| (top..low).flat_map(|y| (left..right).map(move |x| (y * size.0 + x) * 4)).map(|o| [i.rgba[o], i.rgba[o + 1], i.rgba[o + 2]]).collect();
    Some(strip(size, cut(area(size)), cut(party(size))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen with one of the faces drawn where the game has it.
    fn drawn(size: (usize, usize), off: f32, face: Option<usize>) -> Strip {
        let (left, top, right, low) = area(size);
        let u = unit(size);
        let (x, y, r) = (size.0 as f32 / 2.0 - u * off, size.1 as f32 - u * 0.086, u * 0.058);
        let mut grey = vec![];
        for py in top..low {
            for px in left..right {
                let (a, b) = ((px as f32 - x + r) / (2.0 * r), (py as f32 - y + r) / (1.45 * r));
                let on = (0.0..1.0).contains(&a) && (0.0..1.0).contains(&b);
                grey.push(match face {
                    // darker than the original, like when hurt
                    Some(f) if on => (FACES[f].1[(b * H as f32) as usize * W + (a * W as f32) as usize] as f32 * 0.6) as u8,
                    _ => ((px * 7 + py * 13) % 90) as u8,
                });
            }
        }
        Strip { size, at: (left, top), width: right - left, rgb: vec![], party: (0, vec![]), grey }
    }

    #[test]
    fn knows_them_apart() {
        for size in [(1280, 720), (1920, 1080), (2560, 1440), (3440, 1440), (1920, 1200)] {
            for off in [0.42, 0.488, 0.54, 0.6] {
                assert_eq!(who(&drawn(size, off, Some(0))).map(|x| x.0), Some("Astarion"), "{size:?} {off}");
                assert_eq!(who(&drawn(size, off, Some(1))).map(|x| x.0), Some("Lae'zel"), "{size:?} {off}");
            }
            assert_eq!(who(&drawn(size, 0.488, None)), None);
        }
        assert_eq!(who(&Strip { size: (10, 10), at: (0, 0), width: 0, grey: vec![], rgb: vec![], party: (0, vec![]) }), None);
    }

    /// Never crashes on whatever screen it's run on.
    #[test]
    fn looks() {
        look();
    }

    /// Real screenshots, named after who's selected: "Astarion-1.png", "none-3.png".
    #[test]
    fn screenshots() {
        let Ok(dir) = std::env::var("BG3_SHOTS") else { return };
        let mut wrong = vec![];
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let s = picture(&f.path()).unwrap();
            println!("{name} {:?}", scores(&s));
            if who(&s).map_or("none", |x| x.0) != name.split('-').next().unwrap() {
                wrong.push(name);
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
