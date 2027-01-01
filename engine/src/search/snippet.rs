//! The two lines under a result: the place in the page where the words are, not the beginning of it.

use crate::page::Stored;
use crate::text::{self, Token};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// A piece of text. `hit` is what somebody was looking for.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Piece {
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hit: bool,
}

/// Which word belongs to which part of the query, and how much each part says.
pub struct Wanted {
    pub words: HashMap<String, usize>,
    pub worth: Vec<f32>,
}

fn find(text: &str, wanted: &Wanted) -> Vec<(Token, Option<usize>)> {
    let mut all: Vec<(Token, Option<usize>)> = vec![];
    text::tokens(text, |t| {
        let part = wanted.words.get(&t.word).copied();
        if all.last().is_some_and(|l| l.0.at == t.at || l.0.to > t.from) {
            // One word in two forms. Whichever somebody looked for counts.
            if let Some(last) = all.last_mut()
                && last.1.is_none()
                && part.is_some()
            {
                *last = (t, part);
            }
        } else {
            all.push((t, part));
        }
    });
    all
}

/// Cuts a text into what was looked for and what is around it.
pub fn mark(text: &str, wanted: &Wanted) -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![];
    let mut at = 0;
    let mut add = |text: &str, hit: bool| {
        if text.is_empty() {
            return;
        }
        match out.last_mut() {
            Some(last) if last.hit == hit => last.text.push_str(text),
            // Two hits with a space between them are one.
            _ => out.push(Piece { text: text.into(), hit }),
        }
    };
    for (t, part) in find(text, wanted) {
        if part.is_some() && t.from >= at {
            add(&text[at..t.from], false);
            add(&text[t.from..t.to], true);
            at = t.to;
        }
    }
    add(&text[at..], false);
    out
}

const LONG: usize = 34;

/// The best place in a text, in words, and how good it is.
fn best_window(tokens: &[(Token, Option<usize>)], worth: &[f32]) -> (usize, usize, f32) {
    let mut best = (0, tokens.len().min(LONG), 0.0);
    let hits: Vec<usize> = tokens.iter().enumerate().filter(|(_, t)| t.1.is_some()).map(|(i, _)| i).collect();
    for (n, &first) in hits.iter().enumerate() {
        let (mut seen, mut score, mut last, mut end) = (HashSet::new(), 0.0, None, first);
        for &i in hits[n..].iter().take_while(|i| **i < first + LONG - 4) {
            let part = tokens[i].1.unwrap();
            score += if seen.insert(part) { worth[part] } else { worth[part] * 0.12 };
            // Side by side, and in the order they were typed.
            if last.is_some_and(|(at, p)| at + 1 == i && p + 1 == part) {
                score += worth[part] * 0.4;
            }
            last = Some((i, part));
            end = i;
        }
        if score > best.2 {
            // A few words before it, or from the beginning of the sentence.
            let room = (LONG - (end - first + 1)) / 3;
            best = (first.saturating_sub(room.clamp(3, 9)), 0, score);
            best.1 = (best.0 + LONG).min(tokens.len());
        }
    }
    best
}

pub fn snippet(page: &Stored, wanted: &Wanted) -> Vec<Piece> {
    if page.no_lines {
        return vec![];
    }
    let worth: f32 = wanted.worth.iter().sum();
    let mut best: Option<(f32, usize, Vec<(Token, Option<usize>)>, usize, usize)> = None;
    // What the page says about itself is usually written better than what is in the middle of it.
    let texts: Vec<&str> = std::iter::once(page.description.as_str()).chain(page.blocks.iter().filter(|b| !b.heading).map(|b| b.text.as_str())).collect();
    let mut read = 0;
    for (i, text) in texts.iter().enumerate().take(600) {
        if text.len() < 2 {
            continue;
        }
        // Somewhere it has to end, and sooner when there is a good place already.
        read += text.len();
        if best.as_ref().is_some_and(|b| read > 200_000 || read > 30_000 && b.0 > worth) {
            break;
        }
        let tokens = find(text, wanted);
        let (from, to, mut score) = best_window(&tokens, &wanted.worth);
        if i == 0 {
            score += worth * 0.15;
        }
        score -= (i as f32 * 0.002 * worth).min(worth * 0.15);
        if tokens.len() < 7 {
            score *= 0.5;
        }
        // Checksums and keys are nothing to read.
        if tokens[from..to].iter().any(|t| t.0.word.len() > 36) {
            score *= 0.4;
        }
        // Neither is code, as long as there is somebody talking about it.
        if from < to {
            let here = &text[tokens[from].0.from..tokens[to - 1].0.to];
            let odd = here.chars().filter(|c| "{}[]=;<>$|\\#~".contains(*c)).count();
            if odd * 40 > here.chars().count() {
                score *= 0.45;
            }
        }
        if best.as_ref().is_none_or(|b| score > b.0 + 1e-4) {
            best = Some((score, i, tokens, from, to));
        }
    }
    let Some((_, i, tokens, mut from, to)) = best else { return vec![] };
    let text = texts[i];
    if tokens.is_empty() {
        return vec![Piece { text: text.chars().take(200).collect(), hit: false }];
    }
    // Rather from the beginning of a sentence, if one begins nearby: the last one before the first hit.
    let first = (from..to).find(|i| tokens[*i].1.is_some()).unwrap_or(from);
    let begins = |at: usize| {
        let before = &text[..tokens[at].0.from];
        // With a space after it: the point in 24.04 ends nothing.
        let said = before.trim_end_matches(|c: char| c.is_whitespace() || "\"'“„«([".contains(c));
        at == 0 || said.len() < before.len() && said.ends_with(['.', '!', '?', ':', '…'])
    };
    if let Some(at) = (from.saturating_sub(8)..=first).rev().find(|at| begins(*at)) {
        from = at;
    }
    let to = to.max((from + LONG).min(tokens.len())).min(from + LONG + 6);
    let start = if from == 0 { 0 } else { tokens[from].0.from };
    let end = if to >= tokens.len() { text.len() } else { tokens[to - 1].0.to };
    let mut pieces = mark(&text[start..end], wanted);
    if start > 0
        && let Some(p) = pieces.first_mut()
    {
        p.text.insert_str(0, if p.hit { "" } else { "…" });
    }
    if end < text.len()
        && let Some(p) = pieces.last_mut()
    {
        if p.hit {
            pieces.push(Piece { text: "…".into(), hit: false });
        } else {
            p.text.push('…');
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Block;

    fn wanted(words: &[&str]) -> Wanted {
        Wanted { words: words.iter().enumerate().map(|(i, w)| (w.to_string(), i)).collect(), worth: vec![1.0; words.len()] }
    }
    fn p(text: &str, hit: bool) -> Piece {
        Piece { text: text.into(), hit }
    }

    #[test]
    fn marking() {
        assert_eq!(mark("The Café, in Paris.", &wanted(&["cafe", "paris"])), [p("The ", false), p("Café", true), p(", in ", false), p("Paris", true), p(".", false)]);
        assert_eq!(mark("uses Node.js here", &wanted(&["nodejs"])), [p("uses ", false), p("Node.js", true), p(" here", false)]);
        assert_eq!(mark("", &wanted(&["a"])), []);
    }

    #[test]
    fn rather_words_than_code() {
        let block = |text: &str| Block { heading: false, text: text.into() };
        let blocks = vec![block("services.gnome.enable = true; services.gnome.games = [ ]; gnome.tour = false;"), block("You can have GNOME on your computer in a minute or two, and then it stays.")];
        let page = Stored { url: String::new(), title: String::new(), site_name: String::new(), description: String::new(), blocks, pictures: vec![], trackers: 0, no_copy: false, no_lines: false };
        assert_eq!(snippet(&page, &wanted(&["gnome"]))[0], p("You can have ", false));
    }

    #[test]
    fn finds_the_place() {
        let filler = "Nothing of interest happens in this sentence at all, it only takes up room. ".repeat(6);
        let text = format!("{filler}The starter doubles when sourdough is fed with rye flour twice a day. {filler}");
        let page = Stored { url: String::new(), title: String::new(), site_name: String::new(), description: "A blog about baking.".into(), blocks: vec![Block { heading: false, text }], pictures: vec![], trackers: 0, no_copy: false, no_lines: false };
        let s = snippet(&page, &wanted(&["rye", "sourdough"]));
        let all: String = s.iter().map(|p| p.text.as_str()).collect();
        assert!(all.starts_with("…The starter") && all.contains("rye flour") && all.ends_with('…'), "{all}");
        assert_eq!(s.iter().filter(|p| p.hit).count(), 2);
    }
}
