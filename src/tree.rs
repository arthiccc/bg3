//! The game's two "resource" formats, `.lsx` (XML) and `.lsf` (the same thing
//! in binary), and `.loca`, its text. Resources are read into a flat list of
//! nodes that know their parent.

use std::collections::HashMap;

pub struct Node {
    pub id: String,
    pub parent: Option<usize>,
    /// Translated strings hold their text handle.
    pub attrs: HashMap<String, String>,
}

impl Node {
    pub fn get(&self, key: &str) -> &str {
        self.attrs.get(key).map_or("", String::as_str)
    }
}

pub fn lsx(src: &str) -> Result<Vec<Node>, String> {
    let doc = roxmltree::Document::parse(src).map_err(|e| e.to_string())?;
    let mut out: Vec<Node> = vec![];
    let mut place = HashMap::new();
    for x in doc.descendants().filter(|x| x.has_tag_name("node")) {
        let parent = x.ancestors().skip(1).find_map(|a| place.get(&a.id()).copied());
        let attrs = x
            .children()
            .filter(|c| c.has_tag_name("attribute"))
            .filter_map(|c| Some((c.attribute("id")?.to_string(), c.attribute("handle").or(c.attribute("value"))?.to_string())))
            .collect();
        place.insert(x.id(), out.len());
        out.push(Node { id: x.attribute("id").unwrap_or_default().to_string(), parent, attrs });
    }
    Ok(out)
}

struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (a, b) = self.0.split_at_checked(n).ok_or("the file is cut short")?;
        self.0 = b;
        Ok(a)
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

/// Only what the game ships: version 5 to 7, not compressed again inside the pak.
// XML, but it went to the Shadow-Cursed Lands and came back binary
pub fn lsf(b: &[u8]) -> Result<Vec<Node>, String> {
    let mut b = Bytes(b);
    if b.take(4)? != b"LSOF" {
        return Err("not an lsf file".into());
    }
    let version = b.u32()?;
    if !(5..=7).contains(&version) {
        return Err(format!("lsf version {version} isn't supported"));
    }
    b.take(8)?; // engine version
    // sizes of the five sections, each as (unpacked, packed)
    let mut size = [0; 5];
    for (i, s) in size.iter_mut().enumerate() {
        // version 5 has no second section
        if version == 5 && i == 1 {
            continue;
        }
        *s = b.u32()? as usize;
        if b.u32()? != 0 {
            return Err("compressed lsf isn't supported".into());
        }
    }
    b.take(4)?;
    let siblings = b.u32()? == 1;
    // the second section, names of key attributes, comes last and isn't needed
    let mut strings = Bytes(b.take(size[0])?);
    let (mut nodes, mut attrs, mut values) = (Bytes(b.take(size[2])?), Bytes(b.take(size[3])?), Bytes(b.take(size[4])?));
    let whole = values.0;

    let mut names: Vec<Vec<String>> = vec![];
    for _ in 0..strings.u32()? {
        let mut row = vec![];
        for _ in 0..strings.u16()? {
            let n = strings.u16()? as usize;
            row.push(String::from_utf8_lossy(strings.take(n)?).into_owned());
        }
        names.push(row);
    }
    let name = |h: u32| names.get(h as usize >> 16).and_then(|r| r.get(h as usize & 0xffff)).cloned().ok_or("bad name in lsf");

    let mut out = vec![];
    let mut firsts = vec![];
    while !nodes.0.is_empty() {
        let id = name(nodes.u32()?)?;
        // with sibling links the order is parent, next, first attribute
        let (a, parent) = (nodes.u32()?, nodes.u32()?);
        let parent = if siblings {
            firsts.push(nodes.u32()?);
            a
        } else {
            parent
        };
        out.push(Node { id, parent: (parent != u32::MAX).then_some(parent as usize), attrs: HashMap::new() });
    }
    if siblings {
        let all = attrs.0;
        for (node, first) in out.iter_mut().zip(firsts) {
            let mut at = first;
            while at != u32::MAX {
                let mut r = Bytes(all.get(at as usize * 16..).ok_or("bad attribute in lsf")?);
                let (key, kind, next, offset) = (r.u32()?, r.u32()?, r.u32()?, r.u32()? as usize);
                let len = kind as usize >> 6;
                let v = whole.get(offset..offset + len).ok_or("bad value in lsf")?;
                node.attrs.insert(name(key)?, value(kind & 63, v));
                if next != u32::MAX && next <= at {
                    return Err("attributes in a loop in lsf".into());
                }
                at = next;
            }
        }
    } else {
        while !attrs.0.is_empty() {
            let (key, kind, node) = (attrs.u32()?, attrs.u32()?, attrs.u32()?);
            let v = values.take(kind as usize >> 6)?;
            out.get_mut(node as usize).ok_or("bad node in lsf")?.attrs.insert(name(key)?, value(kind & 63, v));
        }
    }
    Ok(out)
}

// strings that end in nothing, as we all do
fn cstr(b: &[u8]) -> String {
    String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or_default()).into_owned()
}

fn value(kind: u32, b: &[u8]) -> String {
    let short = |n: usize| b.len() >= n;
    match kind {
        1 | 19 if short(1) => b[0].to_string(),
        4 if short(4) => i32::from_le_bytes(b[..4].try_into().unwrap()).to_string(),
        // one or more floats: sizes, positions, rotations
        6 | 11..=13 if short(4) => b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap()).to_string()).collect::<Vec<_>>().join(" "),
        5 if short(4) => u32::from_le_bytes(b[..4].try_into().unwrap()).to_string(),
        20..=23 | 29 | 30 => cstr(b),
        // u16 version, i32 length, handle
        28 if short(6) => cstr(&b[6..]),
        31 if short(16) => {
            let h = |i: &[usize]| i.iter().map(|i| format!("{:02x}", b[*i])).collect::<String>();
            format!("{}-{}-{}-{}-{}", h(&[3, 2, 1, 0]), h(&[5, 4]), h(&[7, 6]), h(&[9, 8]), h(&[11, 10, 13, 12, 15, 14]))
        }
        _ => String::new(),
    }
}

/// Text handle -> text.
// every word in the game walks through here. most of them are Gale's
pub fn loca(b: &[u8]) -> Result<HashMap<String, String>, String> {
    let mut head = Bytes(b);
    if head.take(4)? != b"LOCA" {
        return Err("not a loca file".into());
    }
    let (n, at) = (head.u32()?, head.u32()? as usize);
    let mut texts = Bytes(b.get(at..).ok_or("the file is cut short")?);
    let mut out = HashMap::with_capacity(n as usize);
    for _ in 0..n {
        let key = cstr(head.take(64)?);
        head.u16()?; // version
        let len = head.u32()? as usize;
        out.insert(key, cstr(texts.take(len)?));
    }
    Ok(out)
}

/// The same file with some of its texts changed.
pub fn reword(b: &[u8], mut f: impl FnMut(&str, &str) -> Option<String>) -> Result<Vec<u8>, String> {
    let mut head = Bytes(b);
    if head.take(4)? != b"LOCA" {
        return Err("not a loca file".into());
    }
    let (n, at) = (head.u32()?, head.u32()?);
    let mut texts = Bytes(b.get(at as usize..).ok_or("the file is cut short")?);
    let mut out = b[..12].to_vec();
    let mut body = Vec::with_capacity(b.len());
    for _ in 0..n {
        let (key, version) = (head.take(64)?, head.take(2)?);
        let len = head.u32()? as usize;
        let text = texts.take(len)?;
        let from = body.len();
        match f(&cstr(key), &cstr(text)) {
            Some(new) => {
                body.extend(new.as_bytes());
                body.push(0);
            }
            None => body.extend(text),
        }
        out.extend(key);
        out.extend(version);
        out.extend(((body.len() - from) as u32).to_le_bytes());
    }
    if out.len() != at as usize {
        return Err("the text file isn't laid out as expected".into());
    }
    out.extend(body);
    Ok(out)
}
