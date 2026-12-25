//! Search inside texts: descriptions, quest steps, every line of a conversation.
//! Commas, apostrophes, accents and word order don't matter, and neither do typos.
//!
//! Every different word is kept once. A search first works out which of those a
//! typed word could mean, then looks for lines that have them, which stays fast
//! over all the dialogue.

use std::collections::HashMap;

use crate::search::{distance, letters_of, plain};

/// Added for each thing that makes a match worse.
const PREFIX: u32 = 1;
const INSIDE: u32 = 3;
const TYPO: u32 = 4;
const APART: u32 = 3;
const MISSING: u32 = 9;
// no
const NO: u8 = u8::MAX;

struct Line {
    doc: u32,
    text: String,
    words: Vec<u32>,
}

#[derive(Default)]
pub struct Index {
    vocab: Vec<String>,
    letters: Vec<u32>,
    at: HashMap<String, u32>,
    lines: Vec<Line>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// 0 is the exact words in a row
    pub cost: u32,
    pub doc: usize,
    line: usize,
    word: usize,
}

/// (where it starts, the word without accents and apostrophes)
fn words(s: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = vec![];
    let mut open = false;
    for (i, c) in s.char_indices() {
        if matches!(c, '\'' | '’' | '‘' | '`') {
            continue; // "don't" is typed "dont"
        }
        if !c.is_alphanumeric() {
            open = false;
            continue;
        }
        if !open {
            out.push((i, String::new()));
            open = true;
        }
        out.last_mut().expect("just added").1.extend(c.to_lowercase().map(plain));
    }
    out
}

impl Index {
    pub fn add(&mut self, doc: usize, text: &str) {
        let ids: Vec<u32> = words(text)
            .into_iter()
            .map(|(_, w)| {
                *self.at.entry(w).or_insert_with_key(|w| {
                    self.vocab.push(w.clone());
                    self.letters.push(letters_of(w));
                    self.vocab.len() as u32 - 1
                })
            })
            .collect();
        if !ids.is_empty() {
            self.lines.push(Line { doc: doc as u32, text: text.to_string(), words: ids });
        }
    }

    /// What a typed word could mean: a cost for each known word.
    // reading minds, DC 15. the tadpole gives advantage
    fn means(&self, q: &str, guess: bool, last: bool) -> Vec<u8> {
        let len = q.chars().count();
        let mut out: Vec<u8> = self
            .vocab
            .iter()
            .map(|w| match () {
                _ if w == q => 0,
                // one letter only says something as the start of what's being typed
                _ if (len >= 2 || last) && w.starts_with(q) => PREFIX as u8,
                _ if len >= 3 && w.contains(q) => INSIDE as u8,
                _ => NO,
            })
            .collect();
        // a word that's right isn't a typo for another one
        let known = out.iter().any(|c| *c <= PREFIX as u8);
        if len >= 4 && (guess || !known) && !q.chars().any(|c| c.is_ascii_digit()) {
            let most = if len >= 8 { 2 } else { 1 };
            let mine = letters_of(q);
            for ((w, c), has) in self.vocab.iter().zip(&mut out).zip(&self.letters) {
                if *c != NO || (mine & !has).count_ones() as usize > most {
                    continue;
                }
                let n = w.chars().count();
                if n + most < len {
                    continue;
                }
                // the end may still be missing while typing
                let start: String = w.chars().take(len + 1).collect();
                let whole = n <= len + most;
                if !whole && len < 5 {
                    continue;
                }
                let d = [len - 1, len, len + 1].into_iter().filter(|l| *l <= n).map(|l| edits(q, &start.chars().take(l).collect::<String>())).min().unwrap_or(9);
                let d = if whole { d.min(edits(q, w)) } else { d };
                if d <= most as u32 {
                    let first = w.chars().next() != q.chars().next();
                    *c = (TYPO * d + if first { 2 } else { 0 } + if whole { 0 } else { 1 }) as u8;
                }
            }
        }
        out
    }

    /// The best line of every text that fits, best first.
    pub fn find(&self, query: &str) -> Vec<Hit> {
        let q: Vec<String> = words(query).into_iter().map(|w| w.1).take(12).collect();
        if q.iter().map(|w| w.chars().count()).sum::<usize>() < 2 {
            return vec![];
        }
        for (guess, spare) in [(false, false), (true, false), (true, true)] {
            if spare && q.len() < 3 {
                break;
            }
            let v = self.search(&q, guess, spare);
            if !v.is_empty() {
                return v;
            }
        }
        self.spread(&q)
    }

    fn search(&self, q: &[String], guess: bool, spare: bool) -> Vec<Hit> {
        let single: Vec<Vec<u8>> = q.iter().enumerate().map(|(i, w)| self.means(w, guess, i > 0 && i + 1 == q.len())).collect();
        // "shadow heart" is also Shadowheart
        let joined: Vec<Vec<u8>> = q.windows(2).map(|w| self.means(&w.concat(), false, false)).collect();
        let mut ways: Vec<Vec<&Vec<u8>>> = vec![single.iter().collect()];
        for (i, j) in joined.iter().enumerate().filter(|(_, j)| j.iter().any(|c| *c <= PREFIX as u8)) {
            ways.push(single[..i].iter().chain([j]).chain(&single[i + 2..]).collect());
        }
        let mut best: HashMap<u32, Hit> = HashMap::new();
        for (n, line) in self.lines.iter().enumerate() {
            for way in &ways {
                let Some((cost, word)) = fits(way, &line.words, spare) else { continue };
                let hit = Hit { cost, doc: line.doc as usize, line: n, word };
                let b = best.entry(line.doc).or_insert(hit);
                if hit.cost < b.cost {
                    *b = hit;
                }
            }
        }
        let mut v: Vec<Hit> = best.into_values().collect();
        v.sort_by_key(|h| (h.cost, h.doc));
        v
    }

    /// Texts that have every word, but in different lines.
    fn spread(&self, q: &[String]) -> Vec<Hit> {
        if q.len() < 2 {
            return vec![];
        }
        let means: Vec<Vec<u8>> = q.iter().map(|w| self.means(w, false, false)).collect();
        let mut docs: HashMap<u32, (Vec<u8>, Hit)> = HashMap::new();
        for (n, line) in self.lines.iter().enumerate() {
            for (i, m) in means.iter().enumerate() {
                if let Some((at, c)) = line.words.iter().map(|w| m[*w as usize]).enumerate().min_by_key(|x| x.1).filter(|x| x.1 != NO) {
                    let d = docs.entry(line.doc).or_insert_with(|| (vec![NO; q.len()], Hit { cost: 0, doc: line.doc as usize, line: n, word: at }));
                    d.0[i] = d.0[i].min(c);
                }
            }
        }
        let mut v: Vec<Hit> = docs.into_values().filter(|d| d.0.iter().all(|c| *c != NO)).map(|(c, h)| Hit { cost: MISSING + c.iter().map(|c| *c as u32).sum::<u32>(), ..h }).collect();
        v.sort_by_key(|h| (h.cost, h.doc));
        v
    }

    pub fn line(&self, h: &Hit) -> &str {
        &self.lines[h.line].text
    }

    /// The line, cut so the found word is in sight.
    pub fn excerpt(&self, h: &Hit) -> String {
        let text = self.line(h);
        let all = words(text);
        let at = all.get(h.word).map_or(0, |w| w.0);
        if at < 34 {
            return text.to_string();
        }
        let from = all.iter().map(|w| w.0).filter(|b| *b + 22 >= at).min().unwrap_or(at);
        format!("...{}", &text[from..])
    }
}

/// What it costs to read a line as the typed words, and where the first one is.
fn fits(way: &[&Vec<u8>], line: &[u32], spare: bool) -> Option<(u32, usize)> {
    let (mut cost, mut missing, mut first) = (0u32, 0, None);
    for m in way {
        match line.iter().map(|w| m[*w as usize]).enumerate().min_by_key(|x| x.1).filter(|x| x.1 != NO) {
            Some((at, c)) => {
                cost += c as u32;
                first.get_or_insert(at);
            }
            None if spare && missing == 0 => {
                missing = 1;
                cost += MISSING;
            }
            None => return None,
        }
    }
    // in a row is better than spread out
    if way.len() > 1 {
        let row = |s: usize| way.iter().enumerate().all(|(i, m)| line.get(s + i).is_some_and(|w| m[*w as usize] != NO));
        match (0..line.len()).find(|s| row(*s)) {
            Some(s) => first = Some(s),
            None => cost += APART,
        }
    }
    Some((cost, first?))
}

/// Edits between two whole words.
// you typed "shadowhart". we saw. we said nothing
fn edits(a: &str, b: &str) -> u32 {
    // the shared one lets the match sit anywhere, so the ends are marked
    distance(&format!("\u{1}{a}\u{2}"), &format!("\u{1}{b}\u{2}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> Index {
        let mut x = Index::default();
        for (i, t) in [
            "Volo: You there! A friendly face. You haven't the looks of one of them.",
            "Shadowheart: Trust me, I don't want to be here, either.",
            "Fezzerk: Not a chance! He's ours!",
            "Find the Selûnite Outpost",
            "Astarion: A tale of blood, betrayal and bad hair.",
            "Gale: I'm Gale of Waterdeep.",
        ]
        .iter()
        .enumerate()
        {
            x.add(i, t);
        }
        x
    }

    #[test]
    fn commas_typos_and_order() {
        let x = index();
        let first = |q: &str| x.find(q).first().map(|h| h.doc);
        assert_eq!(first("trust me i dont want"), Some(1));
        assert_eq!(first("trust me, I don't want"), Some(1));
        assert_eq!(first("want trust"), Some(1));
        assert_eq!(first("not a chanse hes ours"), Some(2));
        assert_eq!(first("frendly face"), Some(0));
        assert_eq!(first("freindly fcae"), Some(0));
        assert_eq!(first("selunite"), Some(3));
        assert_eq!(first("shadow heart"), Some(1));
        assert_eq!(first("shadwoheart"), Some(1));
        assert_eq!(first("betray"), Some(4));
        assert_eq!(first("frendly f"), Some(0));
        // one wrong word in a longer quote
        assert_eq!(first("a story of blood betrayal"), Some(4));
        // a word that's right isn't taken for a typo
        assert_eq!(x.find("gale").len(), 1);
        assert_eq!(x.find("tale").len(), 1);
        assert!(x.find("zzzzqq").is_empty());
        assert!(x.find("a").is_empty());
        assert!(x.find(",").is_empty());
    }

    #[test]
    fn shows_the_part_that_fits() {
        let x = index();
        let h = x.find("looks of one")[0];
        assert_eq!(h.cost, 0);
        assert!(x.excerpt(&h).starts_with("...") && x.excerpt(&h).contains("looks of one"));
        assert_eq!(x.excerpt(&x.find("chance")[0]), "Fezzerk: Not a chance! He's ours!");
    }
}
