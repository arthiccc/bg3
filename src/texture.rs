//! Icon sheets: `.dds` textures (DXT1, 3 and 5). From blitzkit-rust.
pub struct Level {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

/// The same picture at full size, half, quarter and so on. Never empty.
pub struct Texture {
    pub levels: Vec<Level>,
}

const MAX_SIDE: usize = 8192;

pub fn dds(b: &[u8]) -> Result<Texture, String> {
    if b.get(..4) != Some(b"DDS ") {
        return Err("not a DDS texture".into());
    }
    let (h, w, count) = (u32_at(b, 12)? as usize, u32_at(b, 16)? as usize, u32_at(b, 28)? as usize);
    let mut at = 128;
    let kind = match b.get(84..88).ok_or("texture too short")? {
        b"DXT1" => 1,
        b"DXT3" => 3,
        b"DXT5" => 5,
        b"DX10" => {
            at += 20;
            match u32_at(b, 128)? {
                70..=72 => 1,
                73..=75 => 3,
                76..=78 => 5,
                k => return Err(format!("unknown DXGI texture format {k}")),
            }
        }
        k => return Err(format!("unknown texture format {}", String::from_utf8_lossy(k))),
    };
    let block = if kind == 1 { 8 } else { 16 };
    let mut levels = vec![];
    for (w, h) in sizes(w, h, count)? {
        let size = w.div_ceil(4) * h.div_ceil(4) * block;
        // a short file just has fewer small copies
        let Some(body) = b.get(at..at + size) else { break };
        levels.push(Level { w, h, px: blocks(body, w, h, kind) });
        at += size;
    }
    if levels.is_empty() { Err("texture too short".into()) } else { Ok(Texture { levels }) }
}

/// Bare DXT5 blocks.
pub fn dxt5(b: &[u8], w: usize, h: usize) -> Result<Vec<[u8; 4]>, String> {
    if b.len() < w * h { Err("texture too short".into()) } else { Ok(blocks(b, w, h, 5)) }
}

/// The game's interface pictures, which are BC7.
// BC7 has eight modes. seven of them are spite
pub fn bc7(b: &[u8]) -> Result<Level, String> {
    if b.get(..4) != Some(b"DDS ") || b.get(84..88) != Some(b"DX10") || !matches!(u32_at(b, 128)?, 97..=99) {
        return Err("not a BC7 texture".into());
    }
    let (h, w) = (u32_at(b, 12)? as usize, u32_at(b, 16)? as usize);
    if w == 0 || h == 0 || w > 4096 || h > 4096 || b.len() < 148 + w.div_ceil(4) * h.div_ceil(4) * 16 {
        return Err("texture too short".into());
    }
    let mut px = vec![[0; 4]; w * h];
    for (i, block) in b[148..].chunks_exact(16).take(w.div_ceil(4) * h.div_ceil(4)).enumerate() {
        let mut out = [0u8; 64];
        bcdec_rs::bc7(block, &mut out, 16);
        let (bx, by) = (i % w.div_ceil(4) * 4, i / w.div_ceil(4) * 4);
        for (k, p) in out.chunks_exact(4).enumerate() {
            let (x, y) = (bx + k % 4, by + k / 4);
            if x < w && y < h {
                px[y * w + x].copy_from_slice(p);
            }
        }
    }
    Ok(Level { w, h, px })
}

fn blocks(b: &[u8], w: usize, h: usize, kind: u8) -> Vec<[u8; 4]> {
    let block = if kind == 1 { 8 } else { 16 };
    let across = w.div_ceil(4);
    let mut out = vec![[0; 4]; w * h];
    let work = |first: usize, rows: &mut [[u8; 4]]| {
        for (by, strip) in rows.chunks_mut(w * 4).enumerate() {
            for bx in 0..across {
                let at = ((first + by) * across + bx) * block;
                let px = decode_block(&b[at..at + block], kind);
                for y in 0..strip.len() / w {
                    let x1 = (bx * 4 + 4).min(w);
                    strip[y * w + bx * 4..y * w + x1].copy_from_slice(&px[y * 4..y * 4 + x1 - bx * 4]);
                }
            }
        }
    };
    let threads = if w * h < 1 << 18 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8) };
    let per = h.div_ceil(4).div_ceil(threads);
    std::thread::scope(|s| {
        for (k, rows) in out.chunks_mut(per * 4 * w).enumerate() {
            let work = &work;
            s.spawn(move || work(k * per, rows));
        }
    });
    out
}

/// One 4x4 block. `kind` is the number in DXT1, DXT3 or DXT5.
// 16 pixels in a trenchcoat pretending to be a picture
fn decode_block(b: &[u8], kind: u8) -> [[u8; 4]; 16] {
    let c = &b[b.len() - 8..];
    let (c0, c1) = (u16::from_le_bytes([c[0], c[1]]), u16::from_le_bytes([c[2], c[3]]));
    let rgb = |c: u16| {
        let (r, g, b) = ((c >> 11) as u32, (c >> 5 & 63) as u32, (c & 31) as u32);
        [(r * 255 + 15) / 31, (g * 255 + 31) / 63, (b * 255 + 15) / 31]
    };
    let (a, z) = (rgb(c0), rgb(c1));
    let mix = |p: u32, q: u32| {
        let k = |i: usize| ((a[i] * p + z[i] * q + (p + q) / 2) / (p + q)) as u8;
        [k(0), k(1), k(2), 255]
    };
    let see_through = kind == 1 && c0 <= c1;
    let colors = [mix(1, 0), mix(0, 1), if see_through { mix(1, 1) } else { mix(2, 1) }, if see_through { [0; 4] } else { mix(1, 2) }];
    let keys = u32::from_le_bytes(c[4..8].try_into().unwrap());
    let mut out: [[u8; 4]; 16] = std::array::from_fn(|i| colors[(keys >> (i * 2) & 3) as usize]);
    if kind == 3 {
        let bits = u64::from_le_bytes(b[..8].try_into().unwrap());
        for (i, p) in out.iter_mut().enumerate() {
            p[3] = (bits >> (i * 4) & 15) as u8 * 17;
        }
    } else if kind == 5 {
        let (a0, a1) = (b[0] as u32, b[1] as u32);
        let alpha: [u8; 8] = std::array::from_fn(|i| {
            let i = i as u32;
            (match i {
                0 => a0,
                1 => a1,
                _ if a0 > a1 => ((8 - i) * a0 + (i - 1) * a1 + 3) / 7,
                6 => 0,
                7 => 255,
                _ => ((6 - i) * a0 + (i - 1) * a1 + 2) / 5,
            }) as u8
        });
        let bits = u64::from_le_bytes(b[..8].try_into().unwrap()) >> 16;
        for (i, p) in out.iter_mut().enumerate() {
            p[3] = alpha[(bits >> (i * 3) & 7) as usize];
        }
    }
    out
}

fn u32_at(b: &[u8], i: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(b.get(i..i + 4).ok_or("texture too short")?.try_into().unwrap()))
}

fn sizes(w: usize, h: usize, count: usize) -> Result<Vec<(usize, usize)>, String> {
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(format!("odd texture size {w}x{h}"));
    }
    Ok((0..count.clamp(1, 14)).map(|k| ((w >> k).max(1), (h >> k).max(1))).collect())
}
