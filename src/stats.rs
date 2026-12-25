//! The stats `.txt` files: `new entry`, `type`, `using`, `data` lines.
//! A later module can redefine an entry, usually with `using` its own name.

use std::collections::HashMap;

pub struct Entry {
    pub kind: String,
    pub name: String,
    using: Option<String>,
    data: HashMap<String, String>,
    /// what this name meant before this entry replaced it
    before: Option<usize>,
}

#[derive(Default)]
pub struct Stats {
    pub entries: Vec<Entry>,
    latest: HashMap<String, HashMap<String, usize>>,
}

fn quoted(line: &str) -> Vec<&str> {
    line.split('"').skip(1).step_by(2).collect()
}

impl Stats {
    pub fn add(&mut self, src: &str) {
        let mut open: Option<Entry> = None;
        for line in src.lines().map(str::trim) {
            let q = quoted(line);
            if line.starts_with("new entry") && !q.is_empty() {
                self.push(open.take());
                open = Some(Entry { kind: String::new(), name: q[0].into(), using: None, data: HashMap::new(), before: None });
            } else if let (Some(e), Some(first)) = (&mut open, q.first()) {
                if line.starts_with("type") {
                    e.kind = first.to_string();
                } else if line.starts_with("using") {
                    e.using = Some(first.to_string());
                } else if line.starts_with("data") && q.len() > 1 {
                    e.data.insert(first.to_string(), q[1].trim().to_string());
                }
            }
        }
        self.push(open);
    }

    fn push(&mut self, e: Option<Entry>) {
        let Some(mut e) = e else { return };
        let names = self.latest.entry(e.kind.clone()).or_default();
        e.before = names.insert(e.name.clone(), self.entries.len());
        self.entries.push(e);
    }

    pub fn find(&self, kind: &str, name: &str) -> Option<usize> {
        self.latest.get(kind)?.get(name).copied()
    }

    pub fn names(&self, kind: &str) -> Vec<&str> {
        let mut v: Vec<&str> = self.latest.get(kind).into_iter().flat_map(|m| m.keys().map(String::as_str)).collect();
        v.sort();
        v
    }

    // it inherits from itself. it is its own grandfather. ask Orin how that goes
    fn chain(&self, kind: &str, name: &str) -> impl Iterator<Item = &Entry> {
        let next = |e: &Entry| {
            let u = e.using.as_ref()?;
            if *u == e.name { e.before } else { self.find(&e.kind, u) }
        };
        std::iter::successors(self.find(kind, name), move |i| next(&self.entries[*i])).take(64).map(|i| &self.entries[i])
    }

    /// A field, inherited if the entry doesn't set it. Empty when nobody sets it.
    pub fn get(&self, kind: &str, name: &str, key: &str) -> &str {
        self.chain(kind, name).find_map(|e| e.data.get(key)).map_or("", String::as_str)
    }

    /// Whether this name sets the field itself.
    pub fn own(&self, kind: &str, name: &str, key: &str) -> bool {
        self.chain(kind, name).take_while(|e| e.name == name).any(|e| e.data.contains_key(key))
    }

    /// Every field with its final value.
    pub fn all(&self, kind: &str, name: &str) -> HashMap<&str, &str> {
        let mut out = HashMap::new();
        for e in self.chain(kind, name) {
            for (k, v) in &e.data {
                out.entry(k.as_str()).or_insert(v.as_str());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherits_and_overrides() {
        let mut s = Stats::default();
        s.add("new entry \"Base\"\ntype \"Weapon\"\ndata \"Damage\" \"1d8\"\ndata \"Weight\" \"2\"\n\nnew entry \"Sword\"\ntype \"Weapon\"\nusing \"Base\"\ndata \"Weight\" \"3\"");
        assert_eq!(s.get("Weapon", "Sword", "Damage"), "1d8");
        assert_eq!(s.get("Weapon", "Sword", "Weight"), "3");
        // a later module changes one field of each
        s.add("new entry \"Sword\"\ntype \"Weapon\"\nusing \"Sword\"\ndata \"Rarity\" \"Rare\"\nnew entry \"Base\"\ntype \"Weapon\"\nusing \"Base\"\ndata \"Damage\" \"1d10\"");
        assert_eq!(s.get("Weapon", "Sword", "Weight"), "3");
        assert_eq!(s.get("Weapon", "Sword", "Rarity"), "Rare");
        assert_eq!(s.get("Weapon", "Sword", "Damage"), "1d10");
        assert!(s.own("Weapon", "Sword", "Weight") && !s.own("Weapon", "Sword", "Damage"));
        assert_eq!(s.get("Armor", "Sword", "Weight"), "");
    }
}
