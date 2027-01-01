//! What somebody typed, and what they mean by it.

use crate::text;
use serde::Serialize;

/// One thing to find. Several words when it is in quotes, or when they only mean something together.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    /// As it was typed, for showing it again.
    pub said: String,
    pub words: Vec<String>,
    /// Exactly these, in this order, without any relatives.
    pub quoted: bool,
    /// Another word that would do as well: `cats OR dogs`.
    pub or: Vec<Vec<String>>,
    /// “the”, “of”: nice to have.
    pub small: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Query {
    pub parts: Vec<Part>,
    pub not: Vec<Vec<String>>,
    pub sites: Vec<String>,
    pub not_sites: Vec<String>,
    pub in_title: Vec<Vec<String>>,
    pub in_address: Vec<String>,
    pub lang: Option<String>,
    pub after: Option<i64>,
    pub before: Option<i64>,
}

impl Query {
    pub fn parse(text: &str) -> Self {
        let mut q = Self::default();
        let text: String = text.chars().take(400).map(|c| if matches!(c, '“' | '”' | '„' | '«' | '»') { '"' } else { c }).collect();
        let mut rest = text.trim();
        let mut or = false;
        while !rest.is_empty() {
            let minus = rest.starts_with('-') && rest[1..].starts_with(|c: char| c.is_alphanumeric() || c == '"');
            if minus {
                rest = &rest[1..];
            }
            let (piece, quoted, after) = if let Some(inside) = rest.strip_prefix('"') {
                let end = inside.find('"').unwrap_or(inside.len());
                (&inside[..end], true, inside.get(end + 1..).unwrap_or(""))
            } else {
                // site:"a b" is one piece, quotes and all.
                let mut in_quotes = false;
                let end = rest.find(|c: char| {
                    in_quotes ^= c == '"';
                    c.is_whitespace() && !in_quotes
                });
                let end = end.unwrap_or(rest.len());
                (&rest[..end], false, &rest[end..])
            };
            rest = after.trim_start();
            if !quoted && piece == "OR" && !q.parts.is_empty() && !rest.is_empty() {
                or = true;
                continue;
            }
            if !quoted && q.order(piece, minus) {
                continue;
            }
            let words = text::words(piece);
            if words.is_empty() {
                continue;
            }
            if minus {
                q.not.push(words);
            } else if std::mem::take(&mut or)
                && let Some(last) = q.parts.last_mut()
            {
                last.said = format!("{} or {piece}", last.said);
                last.or.push(words);
            } else {
                let small = !quoted && words.len() == 1 && text::is_small(&words[0]);
                q.parts.push(Part { said: piece.into(), words, quoted, or: vec![], small });
            }
        }
        // “the who”, “to be or not to be”: when there is nothing else, the small ones are what it is about.
        if q.parts.iter().all(|p| p.small) {
            q.parts.iter_mut().for_each(|p| p.small = false);
        }
        q.parts.truncate(24);
        q
    }

    /// `site:`, `title:` and so on. Whether it was one of those.
    fn order(&mut self, piece: &str, minus: bool) -> bool {
        let Some((name, value)) = piece.split_once(':') else { return false };
        let value = value.trim_matches('"').trim();
        if value.is_empty() {
            return false;
        }
        match (name.to_ascii_lowercase().as_str(), minus) {
            ("site", minus) => {
                let site = value.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").split('/').next().unwrap_or("").to_lowercase();
                if minus { self.not_sites.push(site) } else { self.sites.push(site) }
            }
            ("title" | "intitle", false) => self.in_title.push(text::words(value)),
            ("url" | "inurl", false) => self.in_address.extend(text::words(value)),
            ("lang" | "language", false) => self.lang = Some(value.to_lowercase().chars().take(2).collect()),
            ("after" | "since", false) => match when(value, false) {
                Some(t) => self.after = Some(t),
                None => return false,
            },
            ("before" | "until", false) => match when(value, false) {
                Some(t) => self.before = Some(t),
                None => return false,
            },
            _ => return false,
        }
        true
    }

    /// Nothing to look for but where: `site:example.com` alone shows what there is.
    pub fn only_filters(&self) -> bool {
        self.parts.is_empty() && self.in_title.is_empty() && self.in_address.is_empty() && (!self.sites.is_empty() || self.lang.is_some() || self.after.is_some() || self.before.is_some())
    }
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty() && self.in_title.is_empty() && self.in_address.is_empty() && !self.only_filters()
    }
}

/// 2024, 2024-05 or 2024-05-17.
fn when(value: &str, _: bool) -> Option<i64> {
    let mut n = value.split('-').map(|p| p.parse::<u32>());
    let (y, m, d) = (n.next()?.ok()?, n.next().unwrap_or(Ok(1)).ok()?, n.next().unwrap_or(Ok(1)).ok()?);
    if !(1990..2200).contains(&y) {
        return None;
    }
    Some(chrono::NaiveDate::from_ymd_opt(y as i32, m, d)?.and_hms_opt(0, 0, 0)?.and_utc().timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words() {
        let q = Query::parse("how to bake Bread");
        assert_eq!(q.parts.iter().map(|p| (p.words[0].as_str(), p.small)).collect::<Vec<_>>(), [("how", true), ("to", true), ("bake", false), ("bread", false)]);
        assert!(Query::parse("the who").parts.iter().all(|p| !p.small));
    }

    #[test]
    fn orders() {
        let q = Query::parse(r#"“sour dough” site:https://www.bread.example/x -site:no.example -pizza title:starter after:2024-05 before:2025 cats OR dogs -"burnt toast" 10:30"#);
        assert_eq!(q.parts[0], Part { said: "sour dough".into(), words: vec!["sour".into(), "dough".into()], quoted: true, or: vec![], small: false });
        assert_eq!((q.sites, q.not_sites), (vec!["bread.example".to_string()], vec!["no.example".to_string()]));
        assert_eq!(q.not, [vec!["pizza".to_string()], vec!["burnt".into(), "toast".into()]]);
        assert_eq!(q.in_title, [vec!["starter".to_string()]]);
        assert_eq!((q.after, q.before), (Some(1_714_521_600), Some(1_735_689_600)));
        assert_eq!((q.parts[1].said.as_str(), q.parts[1].or.len()), ("cats or dogs", 1));
        assert_eq!(q.parts[2].words, ["10", "30"]);
    }

    #[test]
    fn nothing_breaks_it() {
        for s in ["", " ", "\"", "-", "--", "OR", "a OR", "site:", "-\"", "\"\"", ":", "☃", "-site:x \"", "é\"é"] {
            let _ = Query::parse(s);
        }
        assert!(Query::parse("site:x.y").only_filters() && Query::parse("☃").is_empty());
    }
}
