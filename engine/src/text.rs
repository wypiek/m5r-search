//! Words: where they begin and end, and when two of them are the same one.

use rust_stemmers::{Algorithm, Stemmer};
use std::collections::HashSet;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

pub const LONGEST: usize = 40;

/// Scripts that do not put spaces between words. Every character is a word there, and a query has to find them in a row.
pub fn no_spaces(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F | 0x0E00..=0x0E7F | 0x0E80..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF)
}

/// Lower case, without accents. “Ångström” and “angstrom” are the same to anybody looking for it.
pub fn plain(word: &str) -> String {
    if word.is_ascii() {
        return word.to_ascii_lowercase();
    }
    let mut out = String::with_capacity(word.len());
    for c in word.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase) {
        match c {
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            'ø' => out.push('o'),
            'ł' => out.push('l'),
            'đ' | 'ð' => out.push('d'),
            'þ' => out.push_str("th"),
            'ı' => out.push('i'),
            c if is_combining_mark(c) => {}
            c => out.push(c),
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub word: String,
    /// Bytes in the text it came from.
    pub from: usize,
    pub to: usize,
    /// How many words come before it. “node.js” is two words, and both parts of it in one are on the first.
    pub at: u32,
}

/// Goes through a text and gives every word of it, in order.
pub fn tokens(text: &str, mut give: impl FnMut(Token)) {
    let mut at = 0u32;
    let mut chars = text.char_indices().peekable();
    // The last word, when it is tied to the next one by a dot, a dash or a line: e-mail, node.js, snake_case.
    let mut tied: Option<(String, usize, u32)> = None;
    while let Some(&(from, c)) = chars.peek() {
        if no_spaces(c) {
            chars.next();
            give(Token { word: plain(c.encode_utf8(&mut [0; 4])), from, to: from + c.len_utf8(), at });
            at += 1;
            tied = None;
            continue;
        }
        if !c.is_alphanumeric() {
            chars.next();
            tied = None;
            continue;
        }
        let mut to = from;
        let mut raw = String::new();
        while let Some(&(i, c)) = chars.peek() {
            if c.is_alphanumeric() && !no_spaces(c) || is_combining_mark(c) {
                raw.push(c);
                to = i + c.len_utf8();
                chars.next();
            } else if matches!(c, '\'' | '’') {
                // don't is one word, and the 's of somebody's is none.
                let mut rest = text[i + c.len_utf8()..].chars();
                match (rest.next(), rest.next()) {
                    (Some('s' | 'S'), after) if !after.is_some_and(char::is_alphanumeric) => {
                        chars.next();
                        chars.next();
                        break;
                    }
                    (Some(n), _) if n.is_alphabetic() => drop(chars.next()),
                    _ => break,
                }
            } else {
                break;
            }
        }
        // c++, c# and f# would all be the letter otherwise.
        if raw.chars().count() <= 2 && raw.chars().all(|c| c.is_ascii_alphabetic()) {
            if text[to..].starts_with("++") {
                raw.push_str("++");
                to += 2;
                chars.next();
                chars.next();
            } else if text[to..].starts_with('#') && !text[to + 1..].starts_with(|c: char| c.is_alphanumeric()) {
                raw.push('#');
                to += 1;
                chars.next();
            }
        }
        let word = plain(&raw);
        if word.is_empty() || word.len() > LONGEST * 2 {
            tied = None;
            continue;
        }
        if let Some((before, start, first)) = tied.take()
            && before.len() + word.len() <= 24
        {
            give(Token { word: format!("{before}{word}"), from: start, to, at: first });
        }
        give(Token { word: word.clone(), from, to, at });
        let mut next = text[to..].chars();
        if matches!(next.next(), Some('-' | '.' | '_' | '‑')) && next.next().is_some_and(char::is_alphanumeric) {
            tied = Some((word, from, at));
            chars.next();
        }
        at += 1;
    }
}

/// The words alone, one for every place, as somebody typed them.
pub fn words(text: &str) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    tokens(text, |t| {
        // What is tied together comes in one piece as well, on a place that is taken. Only its parts count here.
        if t.at as usize == all.len() {
            all.push(t.word)
        }
    });
    all
}

/// Words that say nothing about a page. They still count inside quotes, and for what stands next to what.
pub fn is_small(word: &str) -> bool {
    static SMALL: LazyLock<HashSet<&str>> = LazyLock::new(|| {
        "a an and are as at be but by can could did do does for from had has have how i if in into is it its me my of on or our so than that the their them then there these they this to was we were what when where which who whom why will with would you your \
         der die das den dem des ein eine einer eines einem und oder ist sind im am zum zur von mit auf fur wie was wo wer \
         le la les un une des du de et ou est sont dans sur pour par avec que qui comment \
         el los las y o es son en por para con como que del al lo \
         il lo gli i e di da in con su per una uno che come \
         het een en van voor met op \
         o os as um uma e do da dos das em no na com \
         w z na i do jest sa nie jak co"
            .split_whitespace()
            .collect()
    });
    SMALL.contains(word)
}

/// The trunk of a word: running, runs and run have the same one.
pub struct Stems(Vec<Stemmer>);

impl Stems {
    /// English always, and the languages of whoever is asking.
    pub fn for_languages<'a>(langs: impl IntoIterator<Item = &'a str>) -> Self {
        let mut all = vec![Algorithm::English];
        for lang in langs {
            let one = match lang.get(..2).unwrap_or(lang) {
                "de" => Algorithm::German,
                "fr" => Algorithm::French,
                "es" => Algorithm::Spanish,
                "it" => Algorithm::Italian,
                "nl" => Algorithm::Dutch,
                "pt" => Algorithm::Portuguese,
                "sv" => Algorithm::Swedish,
                "da" => Algorithm::Danish,
                "no" | "nb" | "nn" => Algorithm::Norwegian,
                "fi" => Algorithm::Finnish,
                "ru" => Algorithm::Russian,
                "ro" => Algorithm::Romanian,
                "hu" => Algorithm::Hungarian,
                "tr" => Algorithm::Turkish,
                _ => continue,
            };
            if all.len() < 4 && !all.iter().any(|a| std::mem::discriminant(a) == std::mem::discriminant(&one)) {
                all.push(one);
            }
        }
        Self(all.into_iter().map(Stemmer::create).collect())
    }

    pub fn trunks(&self, word: &str) -> Vec<String> {
        let mut all: Vec<String> = self.0.iter().map(|s| s.stem(word).into_owned()).collect();
        all.dedup();
        all
    }
}

/// A number for a string that stays the same on every machine and in every version. (FNV-1a, stirred at the end.)
pub fn hash(text: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in text.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^= h >> 32;
    h = h.wrapping_mul(0xd6e8_feb8_6659_fd93);
    h ^ (h >> 32)
}

/// Two pages that say nearly the same have nearly the same fingerprint: few bits of it differ. (Charikar's simhash.)
pub fn fingerprint(words: &[&str]) -> u64 {
    let mut sum = [0i32; 64];
    for w in words.windows(3) {
        let h = hash(&w.join(" "));
        for (i, s) in sum.iter_mut().enumerate() {
            *s += if h >> i & 1 == 1 { 1 } else { -1 };
        }
    }
    sum.iter().enumerate().fold(0, |all, (i, s)| if *s > 0 { all | 1 << i } else { all })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str) -> Vec<(String, u32)> {
        let mut out = vec![];
        tokens(text, |t| out.push((t.word, t.at)));
        out
    }

    #[test]
    fn words_begin_and_end_where_they_should() {
        assert_eq!(words("Don't panic, it's Ångström’s café!"), ["dont", "panic", "it", "angstrom", "cafe"]);
        assert_eq!(words("C++ and C# are not C"), ["c++", "and", "c#", "are", "not", "c"]);
        assert_eq!(words("STRASSE straße 3.14 1,000"), ["strasse", "strasse", "3", "14", "1", "000"]);
    }

    #[test]
    fn what_is_tied_together_is_found_both_ways() {
        let t = all("use node.js or e-mail");
        assert!(t.contains(&("nodejs".into(), 1)) && t.contains(&("node".into(), 1)) && t.contains(&("js".into(), 2)));
        assert!(t.contains(&("email".into(), 4)) && t.contains(&("mail".into(), 5)));
    }

    #[test]
    fn scripts_without_spaces_go_by_character() {
        assert_eq!(all("東京 tower"), [("東".into(), 0), ("京".into(), 1), ("tower".into(), 2)]);
    }

    #[test]
    fn places_point_back_into_the_text() {
        let text = "Größe — zählt";
        tokens(text, |t| assert_eq!(plain(&text[t.from..t.to]), t.word));
    }

    #[test]
    fn trunks() {
        let s = Stems::for_languages(["de-DE"]);
        assert_eq!(s.trunks("running")[0], s.trunks("runs")[0]);
        assert_eq!(s.trunks("katzen").last(), s.trunks("katze").last());
    }

    #[test]
    fn fingerprints_of_twins_are_close() {
        let a: Vec<String> = (0..200).map(|i| format!("w{}", i * 7 % 61)).collect();
        let mut b = a.clone();
        b[90] = "other".into();
        let f = |v: &[String]| fingerprint(&v.iter().map(String::as_str).collect::<Vec<_>>());
        assert!((f(&a) ^ f(&b)).count_ones() <= 6);
        let c: Vec<String> = (0..200).map(|i| format!("x{}", i * 11 % 97)).collect();
        assert!((f(&a) ^ f(&c)).count_ones() > 15);
    }
}
