//! Numbered arrows over the game, on the buttons to press. A window of its own
//! that clicks go straight through.
// the hand cursor from a 90s point and click, back from retirement

/// A picture with premultiplied blue, green, red, alpha, the way Windows takes it.
pub struct Picture {
    /// left and top corner in the game
    pub at: (i32, i32),
    pub size: (i32, i32),
    pub px: Vec<[u8; 4]>,
}

const GOLD: [f32; 3] = [255.0, 196.0, 60.0];
const RED: [f32; 3] = [255.0, 92.0, 80.0];
const INK: [f32; 3] = [30.0, 20.0, 10.0];

/// Each number as lines from point to point, in a box from -1 to 1.
const DIGITS: [&[(f32, f32)]; 4] = [
    &[(-0.45, -0.6), (0.1, -1.0), (0.1, 1.0)],
    &[(-0.6, -0.55), (-0.4, -0.88), (0.0, -1.0), (0.4, -0.88), (0.58, -0.5), (0.45, -0.1), (-0.6, 1.0), (0.65, 1.0)],
    &[(-0.55, -0.85), (0.0, -1.0), (0.45, -0.8), (0.5, -0.4), (0.0, -0.08), (0.55, 0.25), (0.55, 0.7), (0.05, 1.0), (-0.6, 0.82)],
    &[(0.35, 1.0), (0.35, -1.0), (-0.65, 0.4), (0.7, 0.4)],
];

fn line(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (d, q) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let t = ((q.0 * d.0 + q.1 * d.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0.0, 1.0);
    (q.0 - d.0 * t).hypot(q.1 - d.1 * t)
}

impl Picture {
    /// Paints whatever is less than 0 away, with a soft edge.
    fn paint(&mut self, mid: (f32, f32), reach: f32, color: [f32; 3], far: impl Fn(f32, f32) -> f32) {
        let mid = (mid.0 - self.at.0 as f32, mid.1 - self.at.1 as f32);
        let span = |m: f32, long: i32| (m - reach).clamp(0.0, long as f32) as i32..(m + reach + 1.0).clamp(0.0, long as f32) as i32;
        for y in span(mid.1, self.size.1) {
            for x in span(mid.0, self.size.0) {
                let a = (0.5 - far(x as f32 + 0.5 - mid.0, y as f32 + 0.5 - mid.1)).clamp(0.0, 1.0);
                if a > 0.0 {
                    let p = &mut self.px[(y * self.size.0 + x) as usize];
                    for (p, c) in p.iter_mut().zip([color[2], color[1], color[0], 255.0]) {
                        *p = (c * a + *p as f32 * (1.0 - a)).round() as u8;
                    }
                }
            }
        }
    }
}

/// Draws them for a game this big. `round` is End Turn, which has no number.
/// `avoid` get a small red cross. Without `full` only the frames.
pub fn draw(size: (usize, usize), press: &[(f32, f32)], round: Option<(f32, f32)>, bad: bool, avoid: &[(f32, f32)], full: bool) -> Picture {
    let u = crate::watch::unit(size);
    let (left, top) = ((size.0 as f32 / 2.0 - u * 0.75).max(0.0) as i32, (size.1 as f32 - u * 0.34).max(0.0) as i32);
    let long = ((u * 1.45) as i32).min(size.0 as i32 - left);
    let high = size.1 as i32 - top;
    let mut p = Picture { at: (left, top), size: (long, high), px: vec![[0; 4]; (long * high) as usize] };
    let color = if bad { RED } else { GOLD };
    // everything below is measured on a 1440p screen
    let k = u / 1440.0;
    let half = 29.0 * k;
    for b in press {
        for (wide, c) in [(8.0 * k, INK), (5.0 * k, color)] {
            p.paint(*b, 40.0 * k, c, |x, y| {
                let (qx, qy) = (x.abs() - half + 7.0 * k, y.abs() - half + 7.0 * k);
                (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - 7.0 * k).abs() - wide / 2.0
            });
        }
    }
    if let Some(e) = round {
        for (wide, c) in [(10.0 * k, INK), (7.0 * k, color)] {
            p.paint(e, 100.0 * k, c, |x, y| (x.hypot(y) - 80.0 * k).abs() - wide / 2.0);
        }
    }
    if !full {
        return p;
    }
    for b in avoid {
        let at = (b.0 - 18.0 * k, b.1 + 18.0 * k);
        for (r, c) in [(12.5 * k, INK), (10.5 * k, RED)] {
            p.paint(at, 16.0 * k, c, |x, y| x.hypot(y) - r);
        }
        let e = 4.5 * k;
        p.paint(at, 12.0 * k, INK, |x, y| line((x, y), (-e, -e), (e, e)).min(line((x, y), (-e, e), (e, -e))) - 1.6 * k);
    }
    // arrows last, so no frame covers one
    for (n, b) in press.iter().map(|b| (*b, half)).chain(round.map(|e| (e, 84.0 * k))).enumerate() {
        let (b, off) = b;
        // from above, or from below when that would cover another one to press
        let up = if press.iter().any(|o| (o.0 - b.0).abs() < 50.0 * k && (20.0 * k..160.0 * k).contains(&(b.1 - o.1))) { -1.0 } else { 1.0 };
        let tip = b.1 - up * (off + 3.0 * k);
        let ball = (b.0, tip - up * 40.0 * k);
        for (grow, c) in [(2.5 * k, INK), (0.0, color)] {
            p.paint((b.0, tip - up * 13.0 * k), 40.0 * k, c, |x, y| {
                // from the tip up, y is how far along
                let y = 13.0 * k - y * up;
                ((x.abs() - y * 0.8) * 0.78).max(y - 24.0 * k) - grow
            });
            p.paint(ball, 30.0 * k, c, |x, y| x.hypot(y) - 19.0 * k - grow);
        }
        let s = (6.0 * k, 9.0 * k);
        if n < press.len() && let Some(d) = DIGITS.get(n) {
            p.paint(ball, 20.0 * k, INK, |x, y| d.windows(2).map(|l| line((x, y), (l[0].0 * s.0, l[0].1 * s.1), (l[1].0 * s.0, l[1].1 * s.1))).fold(99.0, f32::min) - 2.1 * k);
        }
    }
    p
}

/// The window. Belongs to the thread that made it.
#[cfg(windows)]
pub struct Window {
    id: windows_sys::Win32::Foundation::HWND,
    /// it's left out of screen copies, so it doesn't get in its own way
    pub unseen: bool,
    up: bool,
}

#[cfg(windows)]
impl Window {
    pub fn new() -> Option<Window> {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let name: Vec<u16> = "bg3 arrows\0".encode_utf16().collect();
        // SAFETY: plain Win32 calls. The name outlives them, and Windows copies it
        unsafe {
            let me = GetModuleHandleW(std::ptr::null());
            let mut class: WNDCLASSW = std::mem::zeroed();
            class.lpfnWndProc = Some(DefWindowProcW);
            (class.hInstance, class.lpszClassName) = (me, name.as_ptr());
            RegisterClassW(&class); // fails the second time, which is fine
            let id = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name.as_ptr(), name.as_ptr(), WS_POPUP, 0, 0, 1, 1, std::ptr::null_mut(), std::ptr::null_mut(), me, std::ptr::null());
            if id.is_null() {
                return None;
            }
            let unseen = SetWindowDisplayAffinity(id, WDA_EXCLUDEFROMCAPTURE) != 0;
            Some(Window { id, unseen, up: false })
        }
    }

    /// Shows a picture. `game` is the game's corner on the screen.
    pub fn show(&mut self, p: &Picture, game: (i32, i32)) -> bool {
        use windows_sys::Win32::Foundation::{POINT, SIZE};
        use windows_sys::Win32::Graphics::Gdi::*;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        // SAFETY: the pixels Windows hands out are exactly size.0 * size.1 of 4
        // bytes, and everything made here is given back
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of_val(&info.bmiHeader) as u32;
            (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (p.size.0, -p.size.1);
            (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount, info.bmiHeader.biCompression) = (1, 32, BI_RGB);
            let mut bits = std::ptr::null_mut();
            let map = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            let mut ok = false;
            if !dc.is_null() && !map.is_null() && !bits.is_null() {
                std::ptr::copy_nonoverlapping(p.px.as_ptr().cast::<u8>(), bits.cast::<u8>(), p.px.len() * 4);
                let before = SelectObject(dc, map);
                let at = POINT { x: game.0 + p.at.0, y: game.1 + p.at.1 };
                let size = SIZE { cx: p.size.0, cy: p.size.1 };
                let from = POINT { x: 0, y: 0 };
                let mix = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                ok = UpdateLayeredWindow(self.id, std::ptr::null_mut(), &at, &size, dc, &from, 0, &mix, ULW_ALPHA) != 0;
                SelectObject(dc, before);
            }
            if !map.is_null() {
                DeleteObject(map);
            }
            if !dc.is_null() {
                DeleteDC(dc);
            }
            if ok {
                SetWindowPos(self.id, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                self.up = true;
            }
            ok
        }
    }

    pub fn hide(&mut self) {
        if std::mem::take(&mut self.up) {
            // SAFETY: our own window
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(self.id, windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE) };
        }
    }

    /// Windows expects an answer now and then.
    pub fn answer(&self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        // SAFETY: `m` is filled in before it's used
        unsafe {
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, self.id, 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&m);
            }
        }
    }
}

#[cfg(windows)]
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: our own window, on its own thread
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.id) };
    }
}

/// There's no game elsewhere, so nothing to draw over.
#[cfg(not(windows))]
pub struct Window {
    pub unseen: bool,
}

#[cfg(not(windows))]
impl Window {
    pub fn new() -> Option<Window> {
        Some(Window { unseen: true })
    }
    pub fn show(&mut self, _: &Picture, _: (i32, i32)) -> bool {
        true
    }
    pub fn hide(&mut self) {}
    pub fn answer(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws() {
        for size in [(1280, 720), (2560, 1440), (3440, 1440), (1920, 1200), (640, 360)] {
            let u = crate::watch::unit(size);
            let (x, y) = (size.0 as f32 / 2.0, size.1 as f32 - 0.11 * u);
            let p = draw(size, &[(x, y), (x + 0.2 * u, y)], Some((x + 0.488 * u, size.1 as f32 - 0.086 * u)), false, &[(x - 0.2 * u, y)], true);
            let at = |x: f32, y: f32| p.px[(y as i32 - p.at.1) as usize * p.size.0 as usize + (x as i32 - p.at.0) as usize];
            // the button itself stays clear, its frame doesn't
            assert_eq!(at(x, y), [0; 4], "{size:?}");
            assert!(at(x + 29.0 * u / 1440.0, y)[3] > 200, "{size:?}");
            // the arrow is above it
            assert!(at(x, y - 40.0 * u / 1440.0)[3] > 200, "{size:?}");
            // the cross is in the corner of its button
            assert!(at(x - 0.2 * u - 18.0 * u / 1440.0, y + 9.5 * u / 1440.0)[3] > 200, "{size:?}");
            assert_eq!(at(x - 0.2 * u + 10.0 * u / 1440.0, y - 10.0 * u / 1440.0), [0; 4], "{size:?}");
            // never brighter than see-through allows
            assert!(p.px.iter().all(|p| p[..3].iter().all(|c| *c <= p[3])));
        }
    }

    /// The real thing: goes up, shows on the screen, and lets clicks through.
    #[cfg(windows)]
    #[test]
    fn shows() {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mut w = Window::new().expect("no window");
        let size = (1000, 700);
        let p = draw(size, &[(500.0, 620.0)], None, false, &[], true);
        assert!(w.show(&p, (0, 0)));
        w.answer();
        // SAFETY: our own window
        let (style, there) = unsafe { (GetWindowLongPtrW(w.id, GWL_EXSTYLE) as u32, IsWindowVisible(w.id) != 0) };
        assert!(there);
        assert_eq!(style & (WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST), WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST);
        let gold = |s: &[[u8; 3]]| s.iter().filter(|p| **p == [255, 196, 60]).count();
        let look = || { std::thread::sleep(std::time::Duration::from_millis(400)); crate::watch::grab((400, 500, 600, 700), (0, 0)) };
        let hidden = look().map(|s| gold(&s));
        // SAFETY: our own window
        unsafe { SetWindowDisplayAffinity(w.id, WDA_NONE) };
        let shown = look().map(|s| gold(&s));
        assert!(w.unseen && hidden == Some(0) && shown.is_some_and(|n| n > 100), "unseen {} hidden {hidden:?} shown {shown:?}", w.unseen);
        w.hide();
        // SAFETY: our own window
        assert!(unsafe { IsWindowVisible(w.id) } == 0);
    }
}
