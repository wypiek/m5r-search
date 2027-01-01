//! Finding pages, and putting the right one on top.
//!
//! Two rounds. The first goes through every page that has the words and looks at cheap things only: how often, where,
//! how long the page is, what others think of it. The best few hundred go into the second, which opens their lists
//! of places and looks at how the words stand to each other.

pub mod query;
pub mod snippet;
pub mod vocab;

use crate::index::codec::{BODY, Counts, ListReader, NO_DOC};
use crate::index::segment::{ADULT, Facts, HOME, Segment, lang_name, lang_number};
use crate::index::{Index, View};
use crate::page::{Picture, Stored};
use crate::text::{self, Stems};
use parking_lot::Mutex;
use query::Query;
use serde::Serialize;
use snippet::{Piece, Wanted, mark, snippet};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use vocab::{Learner, Vocab};

/// How many go into the second round.
const SECOND_ROUND: usize = 320;
/// Nobody waits longer than this, however common the words are.
const PATIENCE: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Web,
    Pictures,
    Fresh,
}

/// Three knobs. 0 is the middle for each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Knobs {
    /// -1 old, 1 new.
    pub age: f32,
    /// -1 places nobody has heard of, 1 places everybody knows.
    pub fame: f32,
    /// -1 anything like it, 1 these words and no others.
    pub exact: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Ask {
    pub text: String,
    pub kind: Kind,
    pub page: usize,
    pub per_page: usize,
    pub knobs: Knobs,
    /// The languages of whoever is asking, the best first.
    pub langs: Vec<String>,
    pub safe: bool,
    /// Sites somebody wants to see more of, less of, or not at all.
    pub more: Vec<String>,
    pub less: Vec<String>,
    pub never: Vec<String>,
    /// Look for exactly what was typed, typo and all.
    pub literal: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    pub key: String,
    pub url: String,
    pub site: String,
    pub site_name: String,
    pub title: Vec<Piece>,
    pub text: Vec<Piece>,
    pub lang: &'static str,
    pub published: i64,
    pub fetched: i64,
    pub home: bool,
    pub trackers: u8,
    /// 0 to 100.
    pub fame: u8,
    pub minutes: u32,
    pub picture: Option<PictureOf>,
    /// Words that are not on this page.
    pub missing: Vec<String>,
    /// More from the same place.
    pub also: Vec<Also>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Also {
    pub key: String,
    pub url: String,
    pub title: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PictureOf {
    /// Which page, and which of its pictures.
    pub key: String,
    pub n: usize,
    pub wide: u32,
    pub high: u32,
    pub alt: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Seen {
    #[serde(flatten)]
    pub picture: PictureOf,
    pub src: String,
    pub url: String,
    pub site: String,
    pub title: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Answer {
    pub query: String,
    pub total: u32,
    pub took: f32,
    pub page: usize,
    pub more: bool,
    pub hits: Vec<Hit>,
    pub pictures: Vec<Seen>,
    /// “Did you mean”, when what was typed still found something.
    pub meant: Option<String>,
    /// When it did not, this is what was looked for instead.
    pub instead: Option<String>,
    pub related: Vec<String>,
    /// Not every page has all the words.
    pub loose: bool,
}

/// One way to have a part of the query: a word, or several in a row.
struct Way {
    words: Vec<String>,
    weight: f32,
}

/// A part of the query with every way to have it.
struct Part {
    said: String,
    ways: Vec<Way>,
    idf: f32,
    small: bool,
    must: bool,
    title_only: bool,
    address_only: bool,
}

/// A way, while going through a segment.
struct Row<'a> {
    lists: Vec<ListReader<'a>>,
    weight: f32,
    doc: u32,
    counts: Counts,
    places: Vec<u32>,
}

impl<'a> Row<'a> {
    fn new(s: &'a Segment, way: &Way) -> Option<Self> {
        let lists = way.words.iter().map(|w| s.list(w).map(|l| l.1)).collect::<Option<Vec<_>>>()?;
        let mut row = Self { lists, weight: way.weight, doc: 0, counts: Counts::default(), places: vec![] };
        row.settle(0);
        Some(row)
    }

    fn seek(&mut self, doc: u32) -> u32 {
        if self.doc < doc {
            self.settle(doc);
        }
        self.doc
    }

    /// On to the first page from here on that has all the words in a row.
    fn settle(&mut self, mut doc: u32) {
        if self.lists.len() == 1 {
            self.doc = self.lists[0].seek(doc);
            if self.doc != NO_DOC {
                self.counts = self.lists[0].counts();
            }
            return;
        }
        loop {
            let mut agree = true;
            for l in &mut self.lists {
                let at = l.seek(doc);
                if at != doc {
                    doc = at;
                    agree = false;
                }
                if doc == NO_DOC {
                    self.doc = NO_DOC;
                    return;
                }
            }
            if agree && self.in_a_row() {
                self.doc = doc;
                return;
            }
            if agree {
                doc += 1;
            }
        }
    }

    fn in_a_row(&mut self) -> bool {
        let (mut first, mut next) = (vec![], vec![]);
        self.lists[0].places(&mut first);
        for (i, l) in self.lists.iter().enumerate().skip(1) {
            next.clear();
            l.places(&mut next);
            let mut n = next.iter().copied().peekable();
            first.retain(|p| {
                while n.next_if(|x| *x < p + i as u32).is_some() {}
                n.peek() == Some(&(p + i as u32))
            });
            if first.is_empty() {
                return false;
            }
        }
        let least = |f: fn(Counts) -> u8| self.lists.iter().map(|l| f(l.counts())).min().unwrap_or(0);
        let title = first.iter().filter(|p| **p < BODY).count();
        self.counts = Counts { body: (first.len() - title) as u16, title: title.min(3) as u8, heading: least(|c| c.heading), address: least(|c| c.address), called: least(|c| c.called) };
        self.places = first;
        true
    }

    fn places(&self, out: &mut Vec<u32>) {
        if self.lists.len() == 1 { self.lists[0].places(out) } else { out.extend(&self.places) }
    }
}

struct Lane<'a> {
    rows: Vec<Row<'a>>,
    doc: u32,
}

impl<'a> Lane<'a> {
    fn new(s: &'a Segment, part: &Part) -> Self {
        let rows: Vec<_> = part.ways.iter().filter_map(|w| Row::new(s, w)).collect();
        let doc = rows.iter().map(|r| r.doc).min().unwrap_or(NO_DOC);
        Self { rows, doc }
    }
    fn seek(&mut self, doc: u32) -> u32 {
        if self.doc < doc {
            self.doc = self.rows.iter_mut().map(|r| r.seek(doc)).min().unwrap_or(NO_DOC);
        }
        self.doc
    }
    fn here(&self) -> impl Iterator<Item = &Row<'a>> {
        self.rows.iter().filter(|r| r.doc == self.doc)
    }
}

/// How long pages are on average, which decides what long means.
#[derive(Clone, Copy)]
struct Averages {
    body: f32,
    title: f32,
}

fn often(lane: &Lane, f: &Facts, avg: Averages) -> f32 {
    let body = 1.0 - 0.68 + 0.68 * (f.words as f32 / avg.body).min(12.0);
    let title = 1.0 - 0.55 + 0.55 * (f.title as f32 / avg.title);
    lane.here()
        .map(|r| {
            let c = r.counts;
            r.weight * (c.body as f32 / body + 4.5 * c.title as f32 / title + 1.5 * c.heading as f32 + 2.0 * c.address as f32 + 2.6 * c.called as f32)
        })
        .sum()
}

#[derive(Clone, Copy, PartialEq)]
struct Scored {
    score: f32,
    segment: usize,
    doc: u32,
}
impl Eq for Scored {}
impl PartialOrd for Scored {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Scored {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.score.total_cmp(&o.score).then(o.segment.cmp(&self.segment)).then(o.doc.cmp(&self.doc))
    }
}

/// What is true for a page whatever somebody is looking for.
struct Taste {
    now: i64,
    knobs: Knobs,
    langs: Vec<u8>,
    only_lang: Option<u8>,
    safe: bool,
    kind: Kind,
    sites: HashSet<u64>,
    not_sites: HashSet<u64>,
    more: HashSet<u64>,
    less: HashSet<u64>,
    after: Option<i64>,
    before: Option<i64>,
}

const DAY: f32 = 86_400.0;

impl Taste {
    fn allows(&self, f: &Facts) -> bool {
        !(self.safe && f.flags & ADULT != 0
            || !self.sites.is_empty() && !self.sites.contains(&f.site)
            || self.not_sites.contains(&f.site)
            || self.only_lang.is_some_and(|l| l != f.lang)
            || self.after.is_some_and(|t| f.published < t)
            || self.before.is_some_and(|t| f.published == 0 || f.published >= t)
            || self.kind == Kind::Pictures && f.pictures == 0
            || self.kind == Kind::Fresh && f.published == 0)
    }

    fn of(&self, f: &Facts, weight: u8) -> f32 {
        let fame = weight as f32 / 255.0;
        let known = match self.knobs.fame {
            k if k >= 0.0 => 1.0 + (0.9 + 3.2 * k) * fame,
            // Small places come up, and what everybody knows goes down.
            k => 1.0 + 0.9 * (1.0 + k) * fame - k * (1.1 - 1.9 * fame),
        };
        let days = if f.published > 0 { ((self.now - f.published) as f32 / DAY).max(0.0) } else { f32::NAN };
        let young = |half: f32| if days.is_nan() { 0.0 } else { (-days / half * std::f32::consts::LN_2).exp() };
        let age = match (self.kind, self.knobs.age) {
            (Kind::Fresh, _) => 0.02 + young(4.0) + 0.5 * young(45.0) + 0.1 * young(400.0),
            (_, k) if k > 0.0 => (1.0 - 0.75 * k) + k * (2.2 * young(40.0) + 1.2 * young(365.0)) + 0.1 * young(200.0),
            // No date is no proof of age, but the web forgets to date old things.
            (_, k) if k < 0.0 => 1.0 - k * if days.is_nan() { 0.25 } else { (days / 365.0 / 6.0).min(2.2) - 0.5 },
            _ => 1.0 + 0.12 * young(200.0),
        };
        let lang = if self.only_lang.is_some() || f.lang == 0 || self.langs.is_empty() || self.langs.contains(&f.lang) { 1.0 } else { 0.45 };
        let site = if self.more.contains(&f.site) { 1.9 } else if self.less.contains(&f.site) { 0.35 } else { 1.0 };
        (0.3 + 0.9 * f.quality as f32 / 255.0) * known.max(0.05) * age.max(0.05) * lang * site * (1.0 - 0.02 * f.depth.min(8) as f32)
    }
}

/// Does everything that is about finding.
pub struct Search {
    pub index: Arc<Index>,
    pub learner: Learner,
    cache: Mutex<(u64, VecDeque<(String, Arc<Answer>)>)>,
}

impl Search {
    pub fn new(index: Arc<Index>) -> Arc<Self> {
        Arc::new(Self { index, learner: Learner::default(), cache: Default::default() })
    }

    pub fn ask(&self, ask: &Ask) -> Arc<Answer> {
        let name = format!("{ask:?}");
        let version = self.index.version.load(Relaxed);
        {
            let mut cache = self.cache.lock();
            if cache.0 != version {
                *cache = (version, VecDeque::new());
            }
            if let Some((_, a)) = cache.1.iter().find(|c| c.0 == name) {
                return a.clone();
            }
        }
        let started = Instant::now();
        let mut answer = self.work(ask);
        answer.took = started.elapsed().as_secs_f32() * 1000.0;
        let answer = Arc::new(answer);
        let mut cache = self.cache.lock();
        cache.1.push_back((name, answer.clone()));
        if cache.1.len() > 200 {
            cache.1.pop_front();
        }
        answer
    }

    fn work(&self, ask: &Ask) -> Answer {
        let view = self.index.view();
        let vocab = self.learner.get();
        let q = Query::parse(&ask.text);
        let mut answer = Answer { query: ask.text.trim().into(), page: ask.page, ..Default::default() };
        if q.is_empty() {
            return answer;
        }
        let better = if ask.literal || ask.knobs.exact >= 0.99 { None } else { self.put_right(&ask.text, &q, &vocab) };
        let mut found = self.find(ask, &q, &view, &vocab);
        let mut used = q;
        if let Some(better) = better {
            // Something that is nowhere, or nearly: look for what they meant straight away.
            let again = Query::parse(&better);
            let other = self.find(ask, &again, &view, &vocab);
            if (found.total < 3 || found.loose) && other.total > found.total * 4 && !other.loose {
                (found, used) = (other, again);
                answer.instead = Some(better);
            } else if other.total > found.total * 6 {
                answer.meant = Some(better);
            }
        }
        answer.total = found.total;
        answer.loose = found.loose;
        self.show(ask, &used, found, &view, answer)
    }

    /// A query without its typos, if it has any.
    fn put_right(&self, text: &str, q: &Query, vocab: &Vocab) -> Option<String> {
        let mut out = text.to_string();
        let mut changed = false;
        for p in q.parts.iter().filter(|p| !p.quoted && !p.small && p.or.is_empty() && p.words.len() == 1) {
            let word = &p.words[0];
            let known = vocab.known(word);
            if known > 20 || text::is_small(word) {
                continue;
            }
            if let Some((better, n)) = vocab.meant(word).into_iter().next()
                && n > known * 20
            {
                let at = out.find(p.said.as_str())?;
                out.replace_range(at..at + p.said.len(), &better);
                changed = true;
            }
        }
        changed.then(|| out.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    fn parts(&self, ask: &Ask, q: &Query, view: &View, vocab: &Vocab) -> Vec<Part> {
        let exact = ask.knobs.exact;
        let stems = Stems::for_languages(ask.langs.iter().map(String::as_str));
        let mut parts: Vec<Part> = vec![];
        for (i, p) in q.parts.iter().enumerate() {
            let mut ways = vec![Way { words: p.words.clone(), weight: 1.0 }];
            ways.extend(p.or.iter().map(|o| Way { words: o.clone(), weight: 1.0 }));
            if !p.quoted && p.words.len() > 1 {
                // node.js is nodejs to some.
                ways.push(Way { words: vec![p.words.concat()], weight: 0.95 });
            }
            if !p.quoted && p.words.len() == 1 && exact < 0.6 {
                for w in vocab.relatives(&p.words[0], &stems).iter() {
                    ways.push(Way { words: vec![w.clone()], weight: 0.72 - 0.25 * exact });
                }
                // So is “node js”.
                for (a, b) in [(i.checked_sub(1), Some(i)), (Some(i), Some(i + 1))] {
                    let (Some(a), Some(b)) = (a.and_then(|a| q.parts.get(a)), b.and_then(|b| q.parts.get(b))) else { continue };
                    if !a.quoted && !b.quoted && !a.small && !b.small && a.words.len() == 1 && b.words.len() == 1 {
                        let both = format!("{}{}", a.words[0], b.words[0]);
                        if vocab.known(&both) > 0 {
                            ways.push(Way { words: vec![both], weight: 0.8 });
                        }
                    }
                }
            }
            parts.push(Part { said: p.said.clone(), ways, idf: 0.0, small: p.small, must: p.quoted, title_only: false, address_only: false });
        }
        for words in q.in_title.iter().filter(|w| !w.is_empty()) {
            parts.push(Part { said: words.join(" "), ways: vec![Way { words: words.clone(), weight: 1.0 }], idf: 0.0, small: false, must: true, title_only: true, address_only: false });
        }
        for word in &q.in_address {
            parts.push(Part { said: word.clone(), ways: vec![Way { words: vec![word.clone()], weight: 1.0 }], idf: 0.0, small: false, must: true, title_only: false, address_only: true });
        }
        let pages: f32 = view.iter().map(|s| s.len() as f32).sum::<f32>().max(1.0);
        for p in &mut parts {
            let on: Vec<f32> = p.ways.iter().map(|w| w.words.iter().map(|w| view.iter().filter_map(|s| s.list(w)).map(|l| l.0 as f32).sum::<f32>()).fold(f32::MAX, f32::min) / w.words.len() as f32).collect();
            let most = on.iter().copied().fold(0.0, f32::max);
            let n = most + 0.4 * (on.iter().sum::<f32>() - most);
            p.idf = (1.0 + (pages - n.min(pages) + 0.5) / (n + 0.5)).ln() * if p.small { 0.15 } else { 1.0 };
        }
        parts
    }

    fn find(&self, ask: &Ask, q: &Query, view: &View, vocab: &Vocab) -> Found {
        let hashes = |all: &[String]| all.iter().map(|s| text::hash(s.trim_start_matches("www."))).collect::<HashSet<u64>>();
        let mut not_sites = hashes(&q.not_sites);
        not_sites.extend(hashes(&ask.never));
        let sites = hashes(&q.sites);
        not_sites.retain(|s| !sites.contains(s));
        let taste = Taste {
            now: crate::now(),
            knobs: ask.knobs,
            langs: ask.langs.iter().map(|l| lang_number(l.get(..2).unwrap_or(l))).filter(|l| *l > 0).collect(),
            only_lang: q.lang.as_ref().map(|l| lang_number(l)),
            safe: ask.safe,
            kind: ask.kind,
            more: hashes(&ask.more),
            less: hashes(&ask.less),
            sites,
            not_sites,
            after: q.after,
            before: q.before,
        };
        let parts = self.parts(ask, q, view, vocab);
        let (words, pages) = view.iter().fold(((0u64, 0u64), 0u32), |((b, t), n), s| {
            let (x, y) = s.word_count();
            ((b + x, t + y), n + s.len())
        });
        let avg = Averages { body: (words.0 as f32 / pages.max(1) as f32).max(20.0), title: (words.1 as f32 / pages.max(1) as f32).max(3.0) };
        let all_of_them = self.first_round(view, &parts, q, &taste, avg, 0.999);
        let big = parts.iter().filter(|p| !p.small).count();
        // Hardly anything has all of it. Then most of it will have to do, unless somebody insists.
        let enough = if ask.kind == Kind::Web { 8 } else { 4 };
        if all_of_them.total >= enough || big < 2 || ask.knobs.exact > 0.5 {
            return self.second_round(all_of_them, view, parts, &taste, ask);
        }
        let need = if ask.knobs.exact < -0.3 { 0.35 } else if big > 4 { 0.5 } else { 0.58 };
        let mut most_of_it = self.first_round(view, &parts, q, &taste, avg, need);
        most_of_it.loose = most_of_it.total > all_of_them.total;
        self.second_round(most_of_it, view, parts, &taste, ask)
    }

    fn first_round(&self, view: &View, parts: &[Part], q: &Query, taste: &Taste, avg: Averages, need: f32) -> Found {
        let started = Instant::now();
        let mut best: BinaryHeap<Reverse<Scored>> = BinaryHeap::with_capacity(SECOND_ROUND + 1);
        let mut total = 0;
        let mut keep = |one: Scored| {
            if best.len() < SECOND_ROUND {
                best.push(Reverse(one));
            } else if best.peek().is_some_and(|w| one > w.0) {
                best.pop();
                best.push(Reverse(one));
            }
        };
        let whole: f32 = parts.iter().filter(|p| !p.small).map(|p| p.idf).sum();
        let need = whole * need;
        'segments: for (n, s) in view.iter().enumerate() {
            let weights = s.weights();
            let mut not: Vec<Row> = q.not.iter().filter_map(|words| Row::new(s, &Way { words: words.clone(), weight: 1.0 })).collect();
            if parts.is_empty() {
                for doc in (0..s.len()).filter(|d| !s.is_gone(*d)) {
                    let f = s.facts(doc);
                    if taste.allows(&f) && !not.iter_mut().any(|r| r.seek(doc) == doc) {
                        total += 1;
                        keep(Scored { score: taste.of(&f, weights[doc as usize]) * if f.flags & HOME != 0 { 2.0 } else { 1.0 }, segment: n, doc });
                    }
                }
                continue;
            }
            let mut lanes: Vec<Lane> = parts.iter().map(|p| Lane::new(s, p)).collect();
            // The rarest first. Whatever is left when the rest together would not be enough is where a page has to come from.
            let mut order: Vec<usize> = (0..parts.len()).collect();
            order.sort_by(|a, b| (parts[*b].must, !parts[*b].small, parts[*b].idf).partial_cmp(&(parts[*a].must, !parts[*a].small, parts[*a].idf)).unwrap());
            let leads = if parts[order[0]].must {
                1
            } else {
                let mut rest = 0.0;
                let can_go = order.iter().rev().take_while(|i| parts[**i].small || { rest += parts[**i].idf; rest < need }).count();
                (order.len() - can_go).max(1)
            };
            let mut doc = 0;
            let mut steps = 0u32;
            loop {
                doc = order[..leads].iter().map(|i| lanes[*i].seek(doc)).min().unwrap_or(NO_DOC);
                if doc == NO_DOC {
                    break;
                }
                steps += 1;
                if steps.is_multiple_of(4096) && started.elapsed() > PATIENCE {
                    break 'segments;
                }
                let here = doc;
                doc += 1;
                let (mut has, mut left) = (0.0, whole);
                let fits = order.iter().all(|&i| {
                    let p = &parts[i];
                    let on = lanes[i].seek(here) == here && !(p.title_only && !lanes[i].here().any(|r| r.counts.title > 0)) && !(p.address_only && !lanes[i].here().any(|r| r.counts.address > 0));
                    if !p.small {
                        left -= p.idf;
                        if on {
                            has += p.idf;
                        }
                    }
                    (on || !p.must) && has + left + 1e-3 >= need
                });
                if !fits || s.is_gone(here) {
                    continue;
                }
                let f = s.facts(here);
                if !taste.allows(&f) || not.iter_mut().any(|r| r.seek(here) == here) {
                    continue;
                }
                total += 1;
                let mut score = 0.0;
                for (lane, p) in lanes.iter().zip(parts).filter(|(l, _)| l.doc == here) {
                    let n = often(lane, &f, avg);
                    score += p.idf * n * 2.2 / (n + 1.2);
                }
                score *= if whole > 0.0 { (has / whole).powf(1.6) } else { 1.0 };
                keep(Scored { score: score * taste.of(&f, weights[here as usize]), segment: n, doc: here });
            }
        }
        Found { best: best.into_iter().map(|r| r.0).collect(), total, loose: false, parts: vec![], missing: HashMap::new() }
    }

    fn second_round(&self, mut found: Found, view: &View, parts: Vec<Part>, taste: &Taste, ask: &Ask) -> Found {
        found.best.sort_unstable_by_key(|b| (b.segment, b.doc));
        let big: f32 = parts.iter().filter(|p| !p.small).map(|p| p.idf).sum::<f32>().max(0.01);
        let words: u32 = parts.iter().map(|p| p.ways[0].words.len() as u32).sum();
        let mut lanes: Vec<Lane> = vec![];
        let mut at = usize::MAX;
        for b in &mut found.best {
            if b.segment != at {
                at = b.segment;
                lanes = parts.iter().map(|p| Lane::new(&view[at], p)).collect();
            }
            if parts.is_empty() {
                continue;
            }
            let f = view[at].facts(b.doc);
            let mut places: Vec<(u32, usize)> = vec![];
            let (mut in_title, mut in_address, mut missing) = (0.0, true, 0u32);
            let mut one = vec![];
            for (i, (lane, p)) in lanes.iter_mut().zip(&parts).enumerate() {
                if lane.seek(b.doc) != b.doc {
                    if !p.small {
                        missing |= 1 << i;
                        in_address = false;
                    }
                    continue;
                }
                one.clear();
                let (mut title, mut address) = (false, false);
                for r in lane.here() {
                    title |= r.counts.title > 0;
                    address |= r.counts.address > 0;
                    r.places(&mut one);
                }
                if title && !p.small {
                    in_title += p.idf / big;
                }
                in_address &= address || p.small;
                places.extend(one.iter().map(|x| (*x, i)));
            }
            if missing > 0 {
                found.missing.insert((b.segment, b.doc), missing);
            }
            places.sort_unstable();
            places.dedup();
            let near = closeness(&places, &parts, big);
            // It is called just that, or nearly.
            let in_name = parts.iter().enumerate().all(|(i, p)| p.small || places.iter().take_while(|x| x.0 < f.title as u32).any(|x| x.1 == i));
            let called = if !in_name { 0.0 } else if f.title as u32 <= words { 1.1 } else if f.title as u32 == words + 1 { 0.35 } else { 0.0 };
            let mut by = 1.0 + 0.3 * near.0 + 0.5 * near.1 + 0.55 * in_title + called;
            // The front door of the place that is called like this.
            if in_address && f.flags & HOME != 0 {
                by *= 2.6;
            }
            if ask.knobs.exact > 0.0 {
                by *= 1.0 + ask.knobs.exact * (near.1 - 0.5);
            }
            if taste.kind == Kind::Fresh {
                by = 1.0 + (by - 1.0) * 0.5;
            }
            b.score *= by;
        }
        found.best.sort_unstable_by(|a, b| b.cmp(a));
        found.parts = parts;
        found
    }

    /// From the best to what goes on the page: no twins, not five times the same place, and something to read under each.
    fn show(&self, ask: &Ask, q: &Query, found: Found, view: &View, mut answer: Answer) -> Answer {
        let wanted = found.wanted();
        if ask.kind == Kind::Pictures {
            return self.show_pictures(ask, found, &wanted, view, answer);
        }
        let mut seen: Vec<u64> = vec![];
        let mut from_site: HashMap<u64, Vec<(Scored, Facts)>> = HashMap::new();
        let mut line: Vec<(Scored, Facts)> = vec![];
        let crowded = q.sites.is_empty();
        for b in &found.best {
            let f = view[b.segment].facts(b.doc);
            if f.words > 40 && seen.iter().any(|s| (s ^ f.fingerprint).count_ones() <= 3) {
                continue;
            }
            seen.push(f.fingerprint);
            let mates = from_site.entry(f.site).or_default();
            if crowded && mates.len() >= 2 {
                mates.push((*b, f));
                continue;
            }
            mates.push((*b, f));
            // The second from one place has to be clearly good.
            let score = if crowded && mates.len() == 2 { b.score * 0.72 } else { b.score };
            line.push((Scored { score, ..*b }, f));
        }
        line.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
        // When only a few places know about it, all of what they know is worth a line of its own.
        // Otherwise four more go under the first one, and what is left comes after everybody had a turn.
        let few = line.len() < ask.per_page;
        let under = |m: &[(Scored, Facts)]| if few { 0 } else { m.iter().skip(2).take(4).take_while(|x| x.0.score > m[0].0.score * 0.45).count() };
        let mut left: Vec<(Scored, Facts)> = if crowded { from_site.values().flat_map(|m| m.iter().skip(2 + under(m)).copied()).collect() } else { vec![] };
        left.sort_by(|a, b| b.0.score.total_cmp(&a.0.score).then(a.1.key.cmp(&b.1.key)));
        line.extend(left);
        let from = ask.page * ask.per_page;
        answer.more = line.len() > from + ask.per_page;
        let mut shown = HashSet::new();
        let titles: Vec<String> = line.iter().take(24).filter_map(|(b, _)| Some(title_of(&view[b.segment].stored(b.doc).ok()?))).collect();
        for (b, f) in line.iter().skip(from).take(ask.per_page) {
            let s = &view[b.segment];
            let Ok(page) = s.stored(b.doc) else { continue };
            let also = if crowded && shown.insert(f.site) {
                from_site[&f.site].iter().skip(2).take(under(&from_site[&f.site])).filter_map(|(b, f)| Some((view[b.segment].stored(b.doc).ok()?, f))).map(|(p, f)| Also { key: show_key(f.key), title: title_of(&p), url: p.url }).collect()
            } else {
                vec![]
            };
            let missing = found.missing.get(&(b.segment, b.doc)).map_or(vec![], |bits| found.parts.iter().enumerate().filter(|(i, _)| bits >> i & 1 == 1).map(|(_, p)| p.said.clone()).collect());
            answer.hits.push(hit(&page, f, s.weights()[b.doc as usize], &wanted, missing, also));
        }
        if ask.page == 0 {
            answer.related = related(&titles, q);
        }
        answer
    }

    fn show_pictures(&self, ask: &Ask, found: Found, wanted: &Wanted, view: &View, mut answer: Answer) -> Answer {
        let whole: f32 = wanted.worth.iter().sum::<f32>().max(0.01);
        let mut all: Vec<(f32, Seen)> = vec![];
        let mut seen = HashSet::new();
        let top = found.best.first().map_or(1.0, |b| b.score);
        for b in &found.best {
            let s = &view[b.segment];
            let f = s.facts(b.doc);
            let Ok(page) = s.stored(b.doc) else { continue };
            let title = title_of(&page);
            for (n, p) in page.pictures.iter().enumerate() {
                let mut has: HashSet<usize> = HashSet::new();
                text::tokens(&p.alt, |t| has.extend(wanted.words.get(&t.word).copied()));
                let said: f32 = has.iter().map(|i| wanted.worth[*i]).sum::<f32>() / whole;
                // The first picture of a page that is about it will do, the others have to say so themselves.
                let score = b.score / top * (0.25 + if n == 0 { 0.35 } else { 0.0 } + 1.6 * said) - n as f32 * 0.01;
                if (said < 0.3 && n > 0) || !seen.insert(p.url.clone()) {
                    continue;
                }
                let picture = picture_of(f.key, n, p);
                all.push((score, Seen { picture, src: p.url.clone(), url: page.url.clone(), site: site_of(&page.url), title: title.clone() }));
            }
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        answer.total = all.len() as u32;
        let per_page = ask.per_page * 3;
        answer.more = all.len() > (ask.page + 1) * per_page;
        answer.pictures = all.into_iter().skip(ask.page * per_page).take(per_page).map(|a| a.1).collect();
        answer
    }

    /// What somebody may be about to type.
    pub fn suggest(&self, typed: &str, most: usize) -> Vec<Suggestion> {
        let vocab = self.learner.get();
        let words = text::words(typed);
        if words.is_empty() || typed.chars().count() > 100 {
            return vec![];
        }
        let mut all: Vec<Suggestion> = vec![];
        let mut seen = HashSet::new();
        if words.len() <= 3 && !typed.trim().contains(' ') {
            for s in vocab.sites_like(&typed.trim().to_lowercase(), 2) {
                all.push(Suggestion { text: s.site.clone(), site: true });
            }
        }
        let plain = words.join(" ");
        let ends = typed.ends_with(' ');
        let start = if ends { format!("{plain} ") } else { plain.clone() };
        for t in vocab.titles(&start, most) {
            if seen.insert(text::words(&t).join(" ")) {
                all.push(Suggestion { text: t, site: false });
            }
        }
        // The last word, finished, if the words before it are on a page with it.
        if !ends && all.len() < most && words.last().is_some_and(|w| w.len() > 1) {
            let (last, before) = words.split_last().unwrap();
            let view = self.index.view();
            let typed_before = typed.trim_end().rsplit_once(char::is_whitespace).map_or("", |t| t.0);
            for end in vocab.endings(last, 14) {
                if all.len() >= most {
                    break;
                }
                let together = before.iter().filter(|w| !text::is_small(w)).all(|w| meets(&view, w, end));
                let full = if before.is_empty() { end.to_string() } else { format!("{} {end}", before.join(" ")) };
                if together && full != plain && seen.insert(full) {
                    all.push(Suggestion { text: if typed_before.is_empty() { end.into() } else { format!("{typed_before} {end}") }, site: false });
                }
            }
        }
        all.truncate(most);
        all
    }

    pub fn page(&self, key: u64) -> Option<(Stored, Facts, u8)> {
        let (s, doc) = self.index.find(key)?;
        let weight = s.weights()[doc as usize];
        Some((s.stored(doc).ok()?, s.facts(doc), weight))
    }

    /// Some page, any page: where the dial on the front page takes people.
    pub fn somewhere(&self, seed: u64, safe: bool) -> Option<(Stored, Facts)> {
        let view = self.index.view();
        let all: u64 = view.iter().map(|s| s.len() as u64).sum();
        let mut best: Option<(u32, Arc<Segment>, u32, Facts)> = None;
        for i in 0..60 {
            let mut n = text::hash(&format!("{seed}/{i}")) % all.max(1);
            let Some(s) = view.iter().find(|s| if n < s.len() as u64 { true } else { n -= s.len() as u64; false }) else { continue };
            let f = s.facts(n as u32);
            if s.is_gone(n as u32) || safe && f.flags & ADULT != 0 || f.words < 120 {
                continue;
            }
            let good = f.quality as u32 + if f.pictures > 0 { 40 } else { 0 } + if f.depth < 4 { 20 } else { 0 };
            if best.as_ref().is_none_or(|b| good > b.0) {
                best = Some((good, s.clone(), n as u32, f));
            }
            if i > 8 && best.is_some() {
                break;
            }
        }
        let (_, s, doc, f) = best?;
        Some((s.stored(doc).ok()?, f))
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Suggestion {
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub site: bool,
}

/// Whether any page has both.
fn meets(view: &View, a: &str, b: &str) -> bool {
    view.iter().any(|s| {
        let (Some((_, mut a)), Some((_, mut b))) = (s.list(a), s.list(b)) else { return false };
        for _ in 0..2000 {
            let doc = a.doc().max(b.doc());
            if doc == NO_DOC {
                return false;
            }
            if a.seek(doc) == doc && b.seek(doc) == doc {
                return true;
            }
        }
        false
    })
}

struct Found {
    best: Vec<Scored>,
    total: u32,
    loose: bool,
    parts: Vec<Part>,
    /// Which parts are not there, one bit for each.
    missing: HashMap<(usize, u32), u32>,
}

impl Found {
    fn wanted(&self) -> Wanted {
        let mut words = HashMap::new();
        for (i, p) in self.parts.iter().enumerate() {
            for w in p.ways.iter().flat_map(|w| &w.words) {
                words.entry(w.clone()).or_insert(i);
            }
        }
        Wanted { words, worth: self.parts.iter().map(|p| p.idf).collect() }
    }
}

/// How close the words are to each other at the best place (0 to 1), and how many of them follow each other as they were typed (0 to 1).
fn closeness(places: &[(u32, usize)], parts: &[Part], big: f32) -> (f32, f32) {
    let n = parts.len();
    if n < 2 {
        return (1.0, 1.0);
    }
    let mut counts = vec![0u32; n];
    let (mut from, mut has, mut best) = (0, 0.0f32, 0.0f32);
    let worth = |i: usize| if parts[i].small { 0.0 } else { parts[i].idf };
    let mut kinds = 0;
    for &(p, i) in places {
        if counts[i] == 0 {
            has += worth(i);
            kinds += 1;
        }
        counts[i] += 1;
        while counts[places[from].1] > 1 || p - places[from].0 > 60 {
            let j = places[from].1;
            counts[j] -= 1;
            if counts[j] == 0 {
                has -= worth(j);
                kinds -= 1;
            }
            from += 1;
        }
        let wide = (p - places[from].0 + 1) as f32;
        best = best.max(has / big * (kinds as f32 / wide).min(1.0).powf(0.6));
    }
    let mut follows = vec![false; n];
    for w in places.windows(2).chain(places.windows(3).filter(|w| w[1].0 == w[0].0 || w[1].0 == w[2].0)) {
        let (a, b) = (w[0], w[w.len() - 1]);
        if b.0 == a.0 + parts[a.1].ways[0].words.len() as u32 && b.1 == a.1 + 1 {
            follows[a.1] = true;
        }
    }
    (best.min(1.0), follows.iter().filter(|f| **f).count() as f32 / (n - 1) as f32)
}

pub fn show_key(key: u64) -> String {
    format!("{key:016x}")
}
pub fn read_key(key: &str) -> Option<u64> {
    (key.len() == 16).then(|| u64::from_str_radix(key, 16).ok())?
}

pub fn site_of(url: &str) -> String {
    url::Url::parse(url).map(|u| crate::crawl::address::site(&u)).unwrap_or_default()
}

/// What a page is called, without the name of its site, or its address when it has no name.
pub fn title_of(page: &Stored) -> String {
    let site = site_of(&page.url);
    let t = vocab::name_of(&page.title, &page.site_name, &site, false);
    if t.is_empty() { page.url.split_once("://").map_or(page.url.clone(), |u| u.1.into()) } else { t.into() }
}

pub fn picture_of(key: u64, n: usize, p: &Picture) -> PictureOf {
    PictureOf { key: show_key(key), n, wide: p.wide, high: p.high, alt: p.alt.clone() }
}

pub fn hit(page: &Stored, f: &Facts, weight: u8, wanted: &Wanted, missing: Vec<String>, also: Vec<Also>) -> Hit {
    let title = if f.flags & HOME != 0 && !page.title.is_empty() { page.title.clone() } else { title_of(page) };
    Hit {
        key: show_key(f.key),
        site: site_of(&page.url),
        site_name: page.site_name.clone(),
        title: mark(&title, wanted),
        text: snippet(page, wanted),
        url: page.url.clone(),
        lang: lang_name(f.lang),
        published: f.published,
        fetched: f.fetched,
        home: f.flags & HOME != 0,
        trackers: page.trackers,
        fame: (weight as u32 * 100 / 255) as u8,
        minutes: f.words.div_ceil(230),
        picture: page.pictures.iter().enumerate().next().map(|(n, p)| picture_of(f.key, n, p)),
        missing,
        also,
    }
}

/// Where to go from here: what the titles of the best pages have in common besides what was asked.
fn related(titles: &[String], q: &Query) -> Vec<String> {
    let asked: Vec<&str> = q.parts.iter().flat_map(|p| p.words.iter().map(String::as_str)).collect();
    if asked.is_empty() || asked.len() > 4 {
        return vec![];
    }
    let mut count: HashMap<String, (u32, usize)> = HashMap::new();
    let stems = Stems::for_languages([]);
    let same = |w: &str| asked.iter().any(|a| stems.trunks(a) == stems.trunks(w));
    for (i, t) in titles.iter().enumerate() {
        let words = text::words(t);
        let mut here = HashSet::new();
        for long in 1..=2 {
            for w in words.windows(long) {
                let bad = |w: &String| text::is_small(w) || ["com", "org", "net", "www"].contains(&w.as_str()) || w.chars().count() < 3 || w.chars().all(|c| c.is_ascii_digit()) || same(w);
                if !w.iter().any(bad) {
                    here.insert(w.join(" "));
                }
            }
        }
        for h in here {
            count.entry(h).or_insert((0, i)).0 += 1;
        }
    }
    let mut all: Vec<(String, (u32, usize))> = count.into_iter().filter(|(_, (n, _))| *n >= 2 && *n as usize * 2 <= titles.len().max(4)).collect();
    all.sort_by_key(|(w, (n, first))| (Reverse(n * if w.contains(' ') { 3 } else { 2 }), *first));
    let mut out: Vec<String> = vec![];
    for (w, _) in all {
        if !out.iter().any(|o| o.split(' ').any(|p| w.split(' ').any(|x| x == p))) {
            out.push(w);
        }
        if out.len() == 6 {
            break;
        }
    }
    let asked = q.parts.iter().map(|p| if p.quoted { format!("\"{}\"", p.said) } else { p.said.clone() }).collect::<Vec<_>>().join(" ");
    out.into_iter().map(|w| format!("{asked} {w}")).collect()
}

#[cfg(test)]
mod tests;
