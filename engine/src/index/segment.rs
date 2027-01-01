//! A segment: a few thousand pages or a few million, in one file that never changes once it is there.
//!
//! ```text
//! lists     for every word, the pages it is on and where on them
//! words     in order, in blocks of 32, each one as what differs from the one before
//! blocks    where each block of words begins (8 bytes each)
//! facts     64 bytes for every page: what ranking wants to know without opening it
//! stored    the pages themselves, squeezed
//! footer    where all of that is
//! ```

use super::codec::{BODY, Counts, ListReader, ListWriter, NO_DOC, put, take};
use crate::page::Page;
use crate::text;
use anyhow::{Context, Result, ensure};
use memmap2::Mmap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

const MAGIC: u64 = u64::from_le_bytes(*b"m5rseg01");
const IN_BLOCK: usize = 32;
const FACTS: usize = 64;
/// A page longer than this is read up to here.
const WORDS: u32 = 30_000;
/// Nobody needs to know more than this many places of a word on one page.
const PLACES: usize = 1_000;

/// What ranking wants to know about a page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    pub key: u64,
    pub site: u64,
    pub fingerprint: u64,
    /// Seconds since 1970, and 0 when nobody knows.
    pub published: i64,
    pub fetched: i64,
    pub at: u64,
    pub long: u32,
    pub words: u32,
    pub title: u8,
    /// 0 to 255: how much there is to read, and how little is in the way.
    pub quality: u8,
    pub lang: u8,
    pub flags: u8,
    pub pictures: u8,
    /// How many folders deep.
    pub depth: u8,
}

pub const HOME: u8 = 1;
pub const ADULT: u8 = 2;

impl Facts {
    fn write(&self, out: &mut Vec<u8>) {
        for n in [self.key, self.site, self.fingerprint, self.published as u64, self.fetched as u64, self.at] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out.extend_from_slice(&self.long.to_le_bytes());
        out.extend_from_slice(&self.words.to_le_bytes());
        out.extend_from_slice(&[self.title, self.quality, self.lang, self.flags, self.pictures, self.depth, 0, 0]);
    }
    fn read(b: &[u8]) -> Self {
        let n = |i: usize| u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap());
        let m = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        Self { key: n(0), site: n(1), fingerprint: n(2), published: n(3) as i64, fetched: n(4) as i64, at: n(5), long: m(48), words: m(52), title: b[56], quality: b[57], lang: b[58], flags: b[59], pictures: b[60], depth: b[61] }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Footer {
    docs: u32,
    words: u64,
    word_count: u64,
    title_count: u64,
    at_words: u64,
    at_blocks: u64,
    at_facts: u64,
    at_stored: u64,
}

/// Pages on their way into a segment.
#[derive(Default)]
pub struct Builder {
    lists: HashMap<Box<str>, ListWriter>,
    facts: Vec<Facts>,
    stored: Vec<u8>,
    word_count: u64,
    title_count: u64,
}

impl Builder {
    pub fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }
    /// Roughly, in bytes.
    pub fn weight(&self) -> usize {
        self.stored.len() + self.lists.values().map(|l| l.weight()).sum::<usize>()
    }

    pub fn add(&mut self, page: &Page) -> Result<()> {
        let doc = self.facts.len() as u32;
        let mut here: HashMap<String, (Counts, Vec<u32>)> = HashMap::new();
        // What the page is called comes first and the name of its site after it, whichever way round they were.
        // The site says nothing about this page more than about all the others there.
        let name = crate::search::vocab::name_of(&page.title, &page.site_name, &page.site, page.home);
        let whole = if page.title.starts_with(name) { page.title.clone() } else { format!("{name} | {}", page.title.replacen(name, "", 1)) };
        let mut title = 0;
        text::tokens(name, |t| title = title.max(t.at + 1));
        text::tokens(&whole, |t| {
            let e = here.entry(t.word).or_default();
            if t.at < title {
                e.0.title = e.0.title.saturating_add(1);
            } else {
                e.0.heading = e.0.heading.saturating_add(1);
            }
            if t.at < BODY - 10 {
                e.1.push(t.at);
            }
        });
        let mut count = 0;
        for block in &page.blocks {
            // Two apart, so that a phrase does not run over the end of a paragraph.
            let from = BODY + count;
            let mut long = 0;
            if count < WORDS {
                text::tokens(&block.text, |t| {
                    long = long.max(t.at + 1);
                    let e = here.entry(t.word).or_default();
                    if block.heading {
                        e.0.heading = e.0.heading.saturating_add(1);
                    }
                    e.0.body = e.0.body.saturating_add(1);
                    if e.1.len() < PLACES {
                        e.1.push(from + t.at);
                    }
                });
            }
            count += long + 2;
        }
        text::tokens(&page.description, |t| {
            here.entry(t.word).or_default().0.body += 1;
        });
        for (_, alt) in page.pictures.iter().map(|p| (&p.url, &p.alt)) {
            text::tokens(alt, |t| here.entry(t.word).or_default().0.body += 1);
        }
        let address = page.url.split_once("://").map_or(page.url.as_str(), |u| u.1);
        text::tokens(&address.replace(['/', '-', '_', '+'], " "), |t| {
            let e = here.entry(t.word).or_default();
            e.0.address = e.0.address.saturating_add(1);
        });
        for call in &page.called {
            text::tokens(call, |t| {
                let e = here.entry(t.word).or_default();
                e.0.called = e.0.called.saturating_add(1);
            });
        }
        for (word, (counts, mut places)) in here {
            places.sort_unstable();
            places.dedup();
            match self.lists.get_mut(word.as_str()) {
                Some(l) => l.push(doc, counts, &places),
                None => self.lists.entry(word.into()).or_default().push(doc, counts, &places),
            }
        }
        let squeezed = zstd::bulk::compress(&postcard::to_stdvec(&page.stored())?, 6)?;
        self.word_count += count as u64;
        self.title_count += title as u64;
        self.facts.push(Facts {
            key: page.key,
            site: text::hash(&page.site),
            fingerprint: page.fingerprint,
            published: page.published,
            fetched: page.fetched,
            at: self.stored.len() as u64,
            long: squeezed.len() as u32,
            words: count,
            title: title.min(255) as u8,
            quality: page.quality,
            lang: lang_number(&page.lang),
            flags: if page.home { HOME } else { 0 } | if page.adult { ADULT } else { 0 },
            pictures: page.pictures.len().min(255) as u8,
            depth: page.depth,
        });
        self.stored.extend_from_slice(&squeezed);
        Ok(())
    }

    pub fn write(self, path: &Path) -> Result<()> {
        let mut words: Vec<_> = self.lists.into_iter().collect();
        words.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let mut out = FileWriter::new(path)?;
        for (word, list) in words {
            let count = list.count;
            out.list.clear();
            list.finish(&mut out.list);
            out.word(&word, count)?;
        }
        out.finish(&self.facts, |w| Ok(w.write_all(&self.stored)?), self.word_count, self.title_count)
    }
}

/// Puts a segment on the disk, in the order of the file.
struct FileWriter {
    path: PathBuf,
    half: PathBuf,
    file: BufWriter<File>,
    at: u64,
    list: Vec<u8>,
    words: Vec<u8>,
    blocks: Vec<u64>,
    last: String,
    count: u64,
}

impl FileWriter {
    fn new(path: &Path) -> Result<Self> {
        let half = path.with_extension("half");
        let file = BufWriter::with_capacity(1 << 20, File::create(&half)?);
        Ok(Self { path: path.into(), half, file, at: 0, list: vec![], words: vec![], blocks: vec![], last: String::new(), count: 0 })
    }

    /// The word whose list is in `self.list`.
    fn word(&mut self, word: &str, docs: u32) -> Result<()> {
        let same = if self.count.is_multiple_of(IN_BLOCK as u64) {
            self.blocks.push(self.words.len() as u64);
            0
        } else {
            self.last.bytes().zip(word.bytes()).take_while(|(a, b)| a == b).count()
        };
        put(&mut self.words, same as u64);
        put(&mut self.words, (word.len() - same) as u64);
        self.words.extend_from_slice(&word.as_bytes()[same..]);
        put(&mut self.words, docs as u64);
        put(&mut self.words, self.at);
        put(&mut self.words, self.list.len() as u64);
        self.file.write_all(&self.list)?;
        self.at += self.list.len() as u64;
        self.last.clear();
        self.last.push_str(word);
        self.count += 1;
        Ok(())
    }

    fn finish(mut self, facts: &[Facts], stored: impl FnOnce(&mut BufWriter<File>) -> Result<()>, word_count: u64, title_count: u64) -> Result<()> {
        let mut f = Footer { docs: facts.len() as u32, words: self.count, word_count, title_count, at_words: self.at, ..Default::default() };
        self.file.write_all(&self.words)?;
        f.at_blocks = f.at_words + self.words.len() as u64;
        for b in &self.blocks {
            self.file.write_all(&b.to_le_bytes())?;
        }
        f.at_facts = f.at_blocks + self.blocks.len() as u64 * 8;
        let mut b = Vec::with_capacity(FACTS);
        for one in facts {
            b.clear();
            one.write(&mut b);
            self.file.write_all(&b)?;
        }
        f.at_stored = f.at_facts + (facts.len() * FACTS) as u64;
        stored(&mut self.file)?;
        let footer = postcard::to_stdvec(&f)?;
        self.file.write_all(&footer)?;
        self.file.write_all(&(footer.len() as u64).to_le_bytes())?;
        self.file.write_all(&MAGIC.to_le_bytes())?;
        self.file.into_inner()?.sync_all()?;
        // It has its name only once all of it is there.
        fs::rename(&self.half, &self.path)?;
        Ok(())
    }
}

/// A segment that can be read.
pub struct Segment {
    pub id: u64,
    data: Mmap,
    footer: Footer,
    /// One bit for every page that has been replaced or is gone.
    gone: Vec<AtomicU64>,
    gone_count: AtomicU32,
    /// 0 to 255 for every page: how much the rest of the web thinks of it. Worked out again now and then.
    weight: parking_lot::RwLock<Vec<u8>>,
    path: PathBuf,
}

impl Segment {
    pub fn open(path: &Path, id: u64) -> Result<Self> {
        // The file is never written to again, only ever unlinked.
        let data = unsafe { Mmap::map(&File::open(path)?)? };
        let n = data.len();
        ensure!(n > 24 && data[n - 8..] == MAGIC.to_le_bytes(), "{} is not a segment, or only half of one", path.display());
        let long = u64::from_le_bytes(data[n - 16..n - 8].try_into()?) as usize;
        let footer: Footer = postcard::from_bytes(data.get(n - 16 - long..n - 16).context("the footer does not fit")?)?;
        let mut gone: Vec<AtomicU64> = (0..footer.docs.div_ceil(64)).map(|_| AtomicU64::new(0)).collect();
        if let Ok(b) = fs::read(path.with_extension("gone")) {
            for (one, b) in gone.iter_mut().zip(b.chunks_exact(8)) {
                *one = AtomicU64::new(u64::from_le_bytes(b.try_into()?));
            }
        }
        let count = gone.iter().map(|b| b.load(Relaxed).count_ones()).sum();
        let weight = parking_lot::RwLock::new(vec![0; footer.docs as usize]);
        Ok(Self { id, data, footer, gone, gone_count: AtomicU32::new(count), weight, path: path.into() })
    }

    pub fn len(&self) -> u32 {
        self.footer.docs
    }
    pub fn alive(&self) -> u32 {
        self.len() - self.gone_count.load(Relaxed)
    }
    pub fn bytes(&self) -> u64 {
        self.data.len() as u64
    }
    pub fn word_count(&self) -> (u64, u64) {
        (self.footer.word_count, self.footer.title_count)
    }

    pub fn is_gone(&self, doc: u32) -> bool {
        self.gone[doc as usize / 64].load(Relaxed) >> (doc % 64) & 1 == 1
    }
    /// Whether it was still there.
    pub fn remove(&self, doc: u32) -> bool {
        let bit = 1 << (doc % 64);
        let was_there = self.gone[doc as usize / 64].fetch_or(bit, Relaxed) & bit == 0;
        if was_there {
            self.gone_count.fetch_add(1, Relaxed);
        }
        was_there
    }
    pub fn save_gone(&self) -> Result<()> {
        let all: Vec<u8> = self.gone.iter().flat_map(|b| b.load(Relaxed).to_le_bytes()).collect();
        let half = self.path.with_extension("gone-half");
        fs::write(&half, all)?;
        Ok(fs::rename(half, self.path.with_extension("gone"))?)
    }
    /// Takes the files away. Whoever is still reading keeps reading: the data goes when the last one is done.
    pub fn unlink(&self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(self.path.with_extension("gone"));
    }

    pub fn facts(&self, doc: u32) -> Facts {
        let at = self.footer.at_facts as usize + doc as usize * FACTS;
        Facts::read(&self.data[at..at + FACTS])
    }
    pub fn weigh(&self, of: impl Fn(&Facts) -> u8) {
        *self.weight.write() = (0..self.len()).map(|d| of(&self.facts(d))).collect();
    }
    pub fn weights(&self) -> parking_lot::RwLockReadGuard<'_, Vec<u8>> {
        self.weight.read()
    }

    fn squeezed(&self, facts: &Facts) -> &[u8] {
        let at = (self.footer.at_stored + facts.at) as usize;
        &self.data[at..at + facts.long as usize]
    }
    pub fn stored(&self, doc: u32) -> Result<crate::page::Stored> {
        let plain = zstd::bulk::decompress(self.squeezed(&self.facts(doc)), 64 << 20)?;
        Ok(postcard::from_bytes(&plain)?)
    }

    fn block(&self, i: usize) -> &[u8] {
        let at = self.footer.at_blocks as usize + i * 8;
        let from = u64::from_le_bytes(self.data[at..at + 8].try_into().unwrap());
        &self.data[(self.footer.at_words + from) as usize..self.footer.at_blocks as usize]
    }
    fn blocks(&self) -> usize {
        (self.footer.words as usize).div_ceil(IN_BLOCK)
    }

    /// Every word from here on, in order, until `each` has had enough.
    pub fn words_from(&self, from: &str, mut each: impl FnMut(&str, u32, &[u8]) -> bool) {
        // The last block that begins before the word. In the first word of a block nothing is left out.
        let (mut lo, mut hi) = (0, self.blocks());
        while lo < hi {
            let mid = (lo + hi) / 2;
            let mut b = self.block(mid);
            take(&mut b);
            let long = take(&mut b) as usize;
            if &b[..long] <= from.as_bytes() { lo = mid + 1 } else { hi = mid }
        }
        let first = lo.saturating_sub(1);
        if self.blocks() == 0 {
            return;
        }
        let mut data = self.block(first);
        let mut word: Vec<u8> = vec![];
        for _ in first * IN_BLOCK..self.footer.words as usize {
            let same = take(&mut data) as usize;
            let long = take(&mut data) as usize;
            word.truncate(same);
            word.extend_from_slice(&data[..long]);
            data = &data[long..];
            let (docs, at, size) = (take(&mut data) as u32, take(&mut data) as usize, take(&mut data) as usize);
            if word.as_slice() >= from.as_bytes() && !each(std::str::from_utf8(&word).unwrap_or(""), docs, &self.data[at..at + size]) {
                return;
            }
        }
    }

    /// On how many pages a word is, and which.
    pub fn list(&self, word: &str) -> Option<(u32, ListReader<'_>)> {
        let (mut docs, mut at) = (0, None);
        let start = self.data.as_ptr() as usize;
        self.words_from(word, |w, n, list| {
            if w == word {
                docs = n;
                at = Some((list.as_ptr() as usize - start, list.len()));
            }
            false
        });
        at.map(|(at, long)| (docs, ListReader::new(&self.data[at..at + long])))
    }

    /// Several segments into one, without the pages that are gone. Says which page went where.
    pub fn merge(all: &[std::sync::Arc<Segment>], path: &Path) -> Result<Vec<Vec<u32>>> {
        let mut facts = vec![];
        let mut at = 0u64;
        let moved: Vec<Vec<u32>> = all
            .iter()
            .map(|s| {
                (0..s.len())
                    .map(|d| {
                        if s.is_gone(d) {
                            return NO_DOC;
                        }
                        let f = s.facts(d);
                        facts.push(Facts { at, ..f });
                        at += f.long as u64;
                        facts.len() as u32 - 1
                    })
                    .collect()
            })
            .collect();
        let mut out = FileWriter::new(path)?;
        let mut walks: Vec<Walk> = all.iter().map(|s| Walk::new(s)).collect();
        let (mut word, mut places) = (String::new(), vec![]);
        while let Some(next) = walks.iter().filter(|w| w.left).map(|w| w.word.as_slice()).min() {
            word.clear();
            word.push_str(std::str::from_utf8(next)?);
            let mut list = ListWriter::default();
            for (w, moved) in walks.iter_mut().zip(&moved) {
                if !w.left || w.word != word.as_bytes() {
                    continue;
                }
                let mut r = ListReader::new(w.list);
                while r.doc() != NO_DOC {
                    let to = moved[r.doc() as usize];
                    if to != NO_DOC {
                        places.clear();
                        r.places(&mut places);
                        list.push(to, r.counts(), &places);
                    }
                    r.next();
                }
                w.step();
            }
            if list.count > 0 {
                let count = list.count;
                out.list.clear();
                list.finish(&mut out.list);
                out.word(&word, count)?;
            }
        }
        // What is gone still counts in the averages. It is an average.
        let share = facts.len() as f64 / all.iter().map(|s| s.len() as f64).sum::<f64>().max(1.0);
        let sum = |f: fn(&Footer) -> u64| (all.iter().map(|s| f(&s.footer)).sum::<u64>() as f64 * share) as u64;
        out.finish(
            &facts,
            |w| {
                for (s, moved) in all.iter().zip(&moved) {
                    for (d, _) in moved.iter().enumerate().filter(|(_, to)| **to != NO_DOC) {
                        w.write_all(s.squeezed(&s.facts(d as u32)))?;
                    }
                }
                Ok(())
            },
            sum(|f| f.word_count),
            sum(|f| f.title_count),
        )?;
        Ok(moved)
    }
}

/// Goes through all words of a segment.
struct Walk<'a> {
    segment: &'a Segment,
    data: &'a [u8],
    word: Vec<u8>,
    list: &'a [u8],
    done: u64,
    left: bool,
}

impl<'a> Walk<'a> {
    fn new(segment: &'a Segment) -> Self {
        let data = if segment.footer.words > 0 { segment.block(0) } else { &[] };
        let mut w = Self { segment, data, word: vec![], list: &[], done: 0, left: true };
        w.step();
        w
    }
    fn step(&mut self) {
        if self.done == self.segment.footer.words {
            self.left = false;
            return;
        }
        let same = take(&mut self.data) as usize;
        let long = take(&mut self.data) as usize;
        self.word.truncate(same);
        self.word.extend_from_slice(&self.data[..long]);
        self.data = &self.data[long..];
        let (_, at, size) = (take(&mut self.data), take(&mut self.data) as usize, take(&mut self.data) as usize);
        self.list = &self.segment.data[at..at + size];
        self.done += 1;
    }
}

const LANGS: &str = "en de fr es it nl pt sv da no fi pl cs sk hu ro tr ru uk bg el ar he fa hi bn ta te th vi id ms ja ko zh hr sr sl et lv lt ca eu gl af sq mk ka hy az kk uz ur ne mr gu kn ml pa si km lo my eo la";

/// A language in one byte. 0 is “nobody knows”.
pub fn lang_number(lang: &str) -> u8 {
    LANGS.split(' ').position(|l| l == lang).map_or(0, |i| i as u8 + 1)
}
pub fn lang_name(n: u8) -> &'static str {
    (n as usize).checked_sub(1).and_then(|i| LANGS.split(' ').nth(i)).unwrap_or("")
}
