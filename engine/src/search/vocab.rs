//! Everything the index has words for: to find a word's relatives, to put a typo right, and to finish what somebody is typing.

use crate::index::Index;
use crate::index::segment::{ADULT, HOME, Segment};
use crate::text::{self, Stems};
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

const MOST_WORDS: usize = 500_000;
const MOST_TITLES: usize = 400_000;

#[derive(Clone, Debug)]
struct Title {
    plain: Box<str>,
    show: Box<str>,
    weight: f32,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Site {
    pub site: String,
    pub title: String,
    pub pages: u32,
    pub weight: u8,
}

/// What one segment adds. Segments do not change, so this is worked out once for each.
#[derive(Default)]
struct Share {
    titles: Vec<Title>,
    /// Site, the title of its front page if that is in here, pages, weight.
    sites: HashMap<String, (Option<String>, u32, u8)>,
}

#[derive(Default)]
pub struct Vocab {
    words: Vec<(Box<str>, u32)>,
    titles: Vec<Title>,
    /// Words that are in a title. The index has more, but not all of them are ones somebody would write: `ubuntucom`, for one.
    said: HashSet<Box<str>>,
    sites: Vec<Site>,
    relatives: Mutex<HashMap<String, Arc<Vec<String>>>>,
}

/// Keeps a [`Vocab`] that is never far behind the index.
#[derive(Default)]
pub struct Learner {
    now: RwLock<Arc<Vocab>>,
    shares: Mutex<HashMap<u64, Arc<Share>>>,
    knows: Mutex<u64>,
}

impl Learner {
    pub fn get(&self) -> Arc<Vocab> {
        self.now.read().clone()
    }

    /// Reads up on what is new. Takes a while the first time.
    pub fn learn(&self, index: &Index) {
        let version = index.version.load(Relaxed);
        let mut knows = self.knows.lock();
        if *knows == version {
            return;
        }
        let view = index.view();
        let mut shares = self.shares.lock();
        shares.retain(|id, _| view.iter().any(|s| s.id == *id));
        for s in view.iter() {
            shares.entry(s.id).or_insert_with(|| Arc::new(share(s)));
        }
        let vocab = Vocab::from(&view, shares.values().cloned().collect());
        drop(shares);
        *self.now.write() = Arc::new(vocab);
        *knows = version;
    }
}

fn share(s: &Segment) -> Share {
    let mut all = Share::default();
    for d in (0..s.len()).filter(|d| !s.is_gone(*d)) {
        let f = s.facts(d);
        let Ok(page) = s.stored(d) else { continue };
        let Ok(url) = url::Url::parse(&page.url) else { continue };
        let weight = s.weights()[d as usize];
        let site = crate::crawl::address::site(&url);
        let home = f.flags & HOME != 0;
        let e = all.sites.entry(site.clone()).or_default();
        e.1 += 1;
        e.2 = e.2.max(weight);
        if home {
            e.0 = Some(page.title.clone());
        }
        if f.flags & ADULT != 0 || f.quality < 90 {
            continue;
        }
        let title = name_of(&page.title, &page.site_name, &site, home);
        let words = text::words(title);
        if (1..=9).contains(&words.len()) && (3..=64).contains(&title.chars().count()) {
            let weight = weight as f32 / 255.0 + f.quality as f32 / 800.0 + if home { 0.5 } else { 0.0 } - f.depth as f32 * 0.03;
            all.titles.push(Title { plain: words.join(" ").into(), show: title.into(), weight });
        }
    }
    all
}

const AROUND_A_NAME: &[&str] = &[
    "the", "official", "wiki", "blog", "blogs", "docs", "documentation", "site", "website", "home", "homepage", "news", "community", "forum", "forums", "hub", "help", "support", "center", "developers", "com", "org", "net", "io", "dev", "de", "co", "uk",
];

/// “How to bake | The Bread Site” is called “How to bake”.
pub fn name_of<'a>(title: &'a str, site_name: &str, site: &str, home: bool) -> &'a str {
    let parts: Vec<&str> = [" | ", " - ", " — ", " – ", " · ", " • ", " :: ", " » "].iter().find_map(|s| title.contains(s).then(|| title.split(s).map(str::trim).filter(|p| !p.is_empty()).collect())).unwrap_or_else(|| vec![title]);
    let squeeze = |t: &str| text::words(t).concat();
    let (named, label) = (squeeze(site_name), squeeze(site.rsplit('.').nth(1).unwrap_or(site)));
    // “The Official NixOS Wiki” is still only NixOS. “Rye bread” is not bread.example.
    let is_site = |p: &str| {
        let bare = text::words(p).into_iter().filter(|w| !AROUND_A_NAME.contains(&w.as_str())).collect::<String>();
        let whole = squeeze(p);
        !whole.is_empty() && (whole == named || bare == label || whole.trim_start_matches("the") == label)
    };
    if home { parts.first() } else { parts.iter().find(|p| !is_site(p)).or(parts.first()) }.copied().unwrap_or(title)
}

impl Vocab {
    fn from(view: &[Arc<Segment>], shares: Vec<Arc<Share>>) -> Self {
        let pages: u32 = view.iter().map(|s| s.alive()).sum();
        let least = if pages > 20_000 { 2 } else { 1 };
        let mut words: HashMap<Box<str>, u32> = HashMap::new();
        for s in view {
            s.words_from("", |w, n, _| {
                if (2..=30).contains(&w.len()) && !w.starts_with(|c: char| c.is_ascii_digit()) {
                    match words.get_mut(w) {
                        Some(all) => *all += n,
                        None => drop(words.insert(w.into(), n)),
                    }
                }
                true
            });
        }
        let mut words: Vec<_> = words.into_iter().filter(|w| w.1 >= least).collect();
        if words.len() > MOST_WORDS {
            words.select_nth_unstable_by(MOST_WORDS, |a, b| b.1.cmp(&a.1));
            words.truncate(MOST_WORDS);
        }
        words.sort_unstable();

        let mut titles: HashMap<Box<str>, Title> = HashMap::new();
        let mut sites: HashMap<&str, Site> = HashMap::new();
        for share in &shares {
            for t in &share.titles {
                // Said by many pages: a little better known.
                titles.entry(t.plain.clone()).and_modify(|e| e.weight = e.weight.max(t.weight) + 0.04).or_insert_with(|| t.clone());
            }
            for (site, (title, pages, weight)) in &share.sites {
                let e = sites.entry(site).or_insert_with(|| Site { site: site.clone(), title: String::new(), pages: 0, weight: 0 });
                e.pages += pages;
                e.weight = e.weight.max(*weight);
                if let Some(t) = title {
                    e.title = t.clone();
                }
            }
        }
        let mut titles: Vec<Title> = titles.into_values().collect();
        if titles.len() > MOST_TITLES {
            titles.select_nth_unstable_by(MOST_TITLES, |a, b| b.weight.total_cmp(&a.weight));
            titles.truncate(MOST_TITLES);
        }
        titles.sort_unstable_by(|a, b| a.plain.cmp(&b.plain));
        let mut sites: Vec<Site> = sites.into_values().collect();
        sites.sort_unstable_by(|a, b| b.pages.cmp(&a.pages).then(a.site.cmp(&b.site)));
        let said = titles.iter().flat_map(|t| t.plain.split(' ')).map(Box::from).collect();
        Self { words, titles, said, sites, relatives: Default::default() }
    }

    pub fn word_count(&self) -> usize {
        self.words.len()
    }
    /// The biggest first.
    pub fn sites(&self) -> &[Site] {
        &self.sites
    }

    /// On about how many pages a word is.
    pub fn known(&self, word: &str) -> u32 {
        self.words.binary_search_by(|w| (*w.0).cmp(word)).map_or(0, |i| self.words[i].1)
    }

    fn beginning_with(&self, start: &str) -> &[(Box<str>, u32)] {
        let from = self.words.partition_point(|w| &*w.0 < start);
        let long = self.words[from..].partition_point(|w| w.0.starts_with(start));
        &self.words[from..from + long]
    }

    /// Other forms of the same word, the most common first.
    pub fn relatives(&self, word: &str, stems: &Stems) -> Arc<Vec<String>> {
        if word.chars().count() < 3 || word.starts_with(|c: char| c.is_ascii_digit()) {
            return Default::default();
        }
        if let Some(known) = self.relatives.lock().get(word) {
            return known.clone();
        }
        let mut all: Vec<(&str, u32)> = vec![];
        for trunk in stems.trunks(word) {
            // The end of a trunk may have changed: happy and happier meet at happi.
            let chars = trunk.chars().count();
            let start: String = trunk.chars().take((chars - 1).max(3.min(chars))).collect();
            for (w, n) in self.beginning_with(&start) {
                if &**w != word && w.len() <= word.len() + 5 && stems.trunks(w).contains(&trunk) && !all.iter().any(|a| a.0 == &**w) {
                    all.push((w, *n));
                }
            }
        }
        all.sort_unstable_by_key(|a| std::cmp::Reverse(a.1));
        let all = Arc::new(all.into_iter().take(7).map(|a| a.0.to_string()).collect::<Vec<_>>());
        let mut cache = self.relatives.lock();
        if cache.len() > 20_000 {
            cache.clear();
        }
        cache.insert(word.into(), all.clone());
        all
    }

    /// Words that somebody may have meant, the likeliest first.
    pub fn meant(&self, word: &str) -> Vec<(String, u32)> {
        let n = word.len();
        if !word.is_ascii() || !(4..=24).contains(&n) || word.bytes().any(|b| b.is_ascii_digit()) {
            return vec![];
        }
        let most = if n >= 7 { 2 } else { 1 };
        let mut all = vec![];
        let first: Vec<usize> = (0..=n).collect();
        self.reach(word.as_bytes(), most, 0..self.words.len(), 0, &[], &first, &mut all);
        let same_start = |w: &str| if w.as_bytes()[0] == word.as_bytes()[0] { 1.2 } else { 0.0 };
        let score = |(w, n, far): &(&str, u32, usize)| (*n as f32 + 1.0).ln() - *far as f32 * 2.6 + same_start(w);
        all.sort_by(|a, b| score(b).total_cmp(&score(a)));
        all.into_iter().take(5).map(|(w, n, _)| (w.to_string(), n)).collect()
    }

    /// Down the tree that a sorted list of words is, leaving every branch that is already too far away.
    fn reach<'a>(&'a self, word: &[u8], most: usize, range: std::ops::Range<usize>, deep: usize, before: &[usize], row: &[usize], all: &mut Vec<(&'a str, u32, usize)>) {
        let mut i = range.start;
        while i < range.end {
            let (w, n) = &self.words[i];
            let Some(&c) = w.as_bytes().get(deep) else {
                if row[word.len()] <= most && row[word.len()] > 0 {
                    all.push((w, *n, row[word.len()]));
                }
                i += 1;
                continue;
            };
            let end = i + self.words[i..range.end].partition_point(|(w, _)| w.as_bytes().get(deep) == Some(&c));
            let mut next = Vec::with_capacity(row.len());
            next.push(row[0] + 1);
            for j in 1..row.len() {
                let mut best = (row[j] + 1).min(next[j - 1] + 1).min(row[j - 1] + usize::from(word[j - 1] != c));
                // Two letters the wrong way round are one mistake.
                if deep > 0 && j > 1 && word[j - 2] == c && w.as_bytes()[deep - 1] == word[j - 1] {
                    best = best.min(before[j - 2] + 1);
                }
                next.push(best);
            }
            if next.iter().min().is_some_and(|m| *m <= most) {
                self.reach(word, most, i..end, deep + 1, row, &next, all);
            }
            i = end;
        }
    }

    /// Titles that begin like this.
    pub fn titles(&self, start: &str, most: usize) -> Vec<String> {
        let from = self.titles.partition_point(|t| &*t.plain < start);
        let mut best: Vec<&Title> = vec![];
        for t in self.titles[from..].iter().take_while(|t| t.plain.starts_with(start)).take(60_000) {
            let at = best.partition_point(|b| b.weight >= t.weight);
            if at < most {
                best.insert(at, t);
                best.truncate(most);
            }
        }
        best.iter().map(|t| t.show.to_string()).collect()
    }

    /// The index also knows `ubuntucom`, so that ubuntu.com is found without the point. Nobody wants to be offered that.
    fn is_a_word(&self, w: &str) -> bool {
        self.said.contains(w) || !w.contains(['+', '#']) && !(3..w.len().saturating_sub(2)).any(|i| w.is_char_boundary(i) && self.known(&w[..i]) > 0 && self.known(&w[i..]) > 0)
    }

    /// Ways to finish a word.
    pub fn endings(&self, start: &str, most: usize) -> Vec<&str> {
        let mut best: Vec<&(Box<str>, u32)> = vec![];
        for w in self.beginning_with(start).iter().filter(|w| self.is_a_word(&w.0)) {
            let at = best.partition_point(|b| b.1 >= w.1);
            if at < most {
                best.insert(at, w);
                best.truncate(most);
            }
        }
        best.iter().map(|w| &*w.0).collect()
    }

    pub fn sites_like(&self, start: &str, most: usize) -> Vec<&Site> {
        let start = start.trim_start_matches("www.");
        if start.len() < 2 {
            return vec![];
        }
        let mut all: Vec<_> = self.sites.iter().filter(|s| s.site.starts_with(start) || s.site.split('.').any(|p| p.starts_with(start) && p.len() > 3)).collect();
        all.sort_by_key(|s| (!s.site.starts_with(start), std::cmp::Reverse((s.weight, s.pages))));
        all.truncate(most);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocab(words: &[(&str, u32)]) -> Vocab {
        let mut words: Vec<(Box<str>, u32)> = words.iter().map(|(w, n)| ((*w).into(), *n)).collect();
        words.sort();
        Vocab { words, ..Default::default() }
    }

    #[test]
    fn typos() {
        let v = vocab(&[("bread", 90), ("broad", 20), ("breed", 30), ("read", 200), ("sourdough", 50), ("through", 500), ("thorough", 9)]);
        assert_eq!(v.meant("braed")[0].0, "bread");
        assert_eq!(v.meant("sourdoguh")[0].0, "sourdough");
        assert_eq!(v.meant("suordogh")[0].0, "sourdough");
        assert!(v.meant("zzzzzz").is_empty() && v.meant("bread").iter().all(|w| w.0 != "bread"));
    }

    #[test]
    fn relatives() {
        let v = vocab(&[("bake", 9), ("baked", 8), ("baker", 7), ("baking", 10), ("bakes", 3), ("bakelite", 2), ("happy", 4), ("happiness", 2)]);
        let s = Stems::for_languages([]);
        assert_eq!(**v.relatives("bake", &s), ["baking", "baked", "bakes"]);
        assert_eq!(**v.relatives("happy", &s), ["happiness"]);
    }

    #[test]
    fn names() {
        assert_eq!(name_of("How to bake | The Bread Site", "The Bread Site", "bread.example", false), "How to bake");
        assert_eq!(name_of("Node.js — Run JavaScript Everywhere", "", "nodejs.org", true), "Node.js");
        assert_eq!(name_of("Node.js — Node.js 26.1 (LTS)", "", "nodejs.org", false), "Node.js 26.1 (LTS)");
        assert_eq!(name_of("Ubuntu - Install", "", "ubuntu.com", false), "Install");
        assert_eq!(name_of("Rye bread | The Bread Site", "", "bread.example", false), "Rye bread");
        assert_eq!(name_of("Official NixOS Wiki - Steam", "", "wiki.nixos.org", false), "Steam");
    }
}
