//! All segments together, and the one thread that may change them.

pub mod codec;
pub mod segment;

use crate::page::Page;
use crate::text;
use anyhow::{Context, Result};
use parking_lot::{Mutex, RwLock};
use segment::{Builder, Facts, Segment};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// How long a page waits at most before it can be found.
const SOON: Duration = Duration::from_secs(15);
const FULL: usize = 192 << 20;
/// So many segments of about one size become one.
const TOGETHER: usize = 6;

/// Where a page is: which segment, and where in it.
type Place = (u64, u32);
pub type View = Arc<Vec<Arc<Segment>>>;

enum Message {
    Put(Box<Page>),
    Remove(Vec<u64>),
    /// Everything up to here onto the disk, and a word when that is done.
    Flush(SyncSender<()>),
}

pub struct Index {
    dir: PathBuf,
    view: RwLock<View>,
    places: RwLock<HashMap<u64, Place>>,
    next: AtomicU64,
    to_writer: SyncSender<Message>,
    /// Held while segments come and go.
    change: Mutex<()>,
    merging: AtomicBool,
    /// What the web thinks of a page, by its key.
    weights: RwLock<Arc<HashMap<u64, u8>>>,
    /// Goes up whenever there is something new to find.
    pub version: AtomicU64,
}

impl Index {
    pub fn open(dir: &Path) -> Result<Arc<Self>> {
        fs::create_dir_all(dir)?;
        let mut names: Vec<u64> = match fs::read(dir.join("segments.json")) {
            Ok(b) => serde_json::from_slice(&b).context("segments.json cannot be read")?,
            Err(_) => vec![],
        };
        // What is not on the list was on its way in or out when the lights went off.
        for file in fs::read_dir(dir)?.flatten() {
            let path = file.path();
            let number = path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u64>().ok());
            if number.is_some_and(|n| !names.contains(&n)) {
                let _ = fs::remove_file(path);
            }
        }
        let segments = names.iter().map(|id| Ok(Arc::new(Segment::open(&path_of(dir, *id), *id)?))).collect::<Result<Vec<_>>>()?;
        let mut places = HashMap::new();
        for s in &segments {
            for d in (0..s.len()).filter(|d| !s.is_gone(*d)) {
                // Written, but the old one was not crossed out yet: the later one is the right one.
                if let Some((old, doc)) = places.insert(s.facts(d).key, (s.id, d))
                    && let Some(old) = segments.iter().find(|s| s.id == old)
                {
                    old.remove(doc);
                }
            }
        }
        names.sort_unstable();
        let (to_writer, messages) = sync_channel(256);
        let index = Arc::new(Self {
            dir: dir.into(),
            view: RwLock::new(Arc::new(segments)),
            places: RwLock::new(places),
            next: AtomicU64::new(names.last().map_or(1, |n| n + 1)),
            to_writer,
            change: Mutex::new(()),
            merging: AtomicBool::new(false),
            weights: Default::default(),
            version: AtomicU64::new(1),
        });
        let weak = Arc::downgrade(&index);
        std::thread::Builder::new().name("writer".into()).spawn(move || writer(weak, messages))?;
        Ok(index)
    }

    /// What can be found right now. Stays as it is for as long as somebody holds it.
    pub fn view(&self) -> View {
        self.view.read().clone()
    }
    pub fn len(&self) -> usize {
        self.places.read().len()
    }
    pub fn bytes(&self) -> u64 {
        self.view().iter().map(|s| s.bytes()).sum()
    }

    pub fn put(&self, page: Page) {
        let _ = self.to_writer.send(Message::Put(Box::new(page)));
    }
    pub fn remove(&self, keys: Vec<u64>) {
        let _ = self.to_writer.send(Message::Remove(keys));
    }
    /// Waits until everything that was put in before can be found.
    pub fn flush(&self) {
        let (done, wait) = sync_channel(1);
        if self.to_writer.send(Message::Flush(done)).is_ok() {
            let _ = wait.recv();
        }
    }

    pub fn find(&self, key: u64) -> Option<(Arc<Segment>, u32)> {
        let (id, doc) = *self.places.read().get(&key)?;
        let s = self.view().iter().find(|s| s.id == id)?.clone();
        (!s.is_gone(doc)).then_some((s, doc))
    }

    /// The pages of one site. Looks at the facts of every page, which is quick, but not for every key press.
    pub fn of_site(&self, site: &str) -> Vec<(Arc<Segment>, u32, Facts, u8)> {
        let site = text::hash(site);
        let mut all = vec![];
        for s in self.view().iter() {
            let weights = s.weights();
            for d in (0..s.len()).filter(|d| !s.is_gone(*d)) {
                let f = s.facts(d);
                if f.site == site {
                    all.push((s.clone(), d, f, weights[d as usize]));
                }
            }
        }
        all
    }

    pub fn set_weights(&self, weights: HashMap<u64, u8>) {
        let weights = Arc::new(weights);
        *self.weights.write() = weights.clone();
        for s in self.view().iter() {
            s.weigh(|f| weights.get(&f.key).copied().unwrap_or(0));
        }
        self.version.fetch_add(1, Relaxed);
    }

    fn save_list(&self, all: &[Arc<Segment>]) -> Result<()> {
        let half = self.dir.join("segments.half");
        fs::write(&half, serde_json::to_vec(&all.iter().map(|s| s.id).collect::<Vec<_>>())?)?;
        fs::File::open(&half)?.sync_all()?;
        Ok(fs::rename(half, self.dir.join("segments.json"))?)
    }

    fn take_in(&self, builder: Builder) -> Result<()> {
        if builder.is_empty() {
            return Ok(());
        }
        let id = self.next.fetch_add(1, Relaxed);
        let path = path_of(&self.dir, id);
        builder.write(&path)?;
        let new = Arc::new(Segment::open(&path, id)?);
        let weights = self.weights.read().clone();
        new.weigh(|f| weights.get(&f.key).copied().unwrap_or(0));
        let _one_at_a_time = self.change.lock();
        let mut all = self.view().to_vec();
        let mut touched = vec![];
        {
            let mut places = self.places.write();
            for d in 0..new.len() {
                let Some((old, doc)) = places.insert(new.facts(d).key, (id, d)) else { continue };
                // The same page twice in one go: the later one wins here too.
                if old == id {
                    new.remove(doc);
                } else if let Some(s) = all.iter().find(|s| s.id == old) {
                    s.remove(doc);
                    if !touched.contains(&old) {
                        touched.push(old);
                    }
                }
            }
        }
        all.push(new.clone());
        self.save_list(&all)?;
        new.save_gone()?;
        *self.view.write() = Arc::new(all.clone());
        for s in all.iter().filter(|s| touched.contains(&s.id)) {
            s.save_gone()?;
        }
        self.version.fetch_add(1, Relaxed);
        Ok(())
    }

    fn cross_out(&self, keys: &[u64]) -> Result<()> {
        let _one_at_a_time = self.change.lock();
        let view = self.view();
        let mut places = self.places.write();
        let mut touched = vec![];
        for key in keys {
            let Some((id, doc)) = places.remove(key) else { continue };
            if let Some(s) = view.iter().find(|s| s.id == id) {
                s.remove(doc);
                if !touched.contains(&id) {
                    touched.push(id);
                }
            }
        }
        drop(places);
        for s in view.iter().filter(|s| touched.contains(&s.id)) {
            s.save_gone()?;
        }
        self.version.fetch_add(1, Relaxed);
        Ok(())
    }

    /// Which segments should be one: six of about the same size, or one that is mostly holes.
    fn worth_merging(&self) -> Vec<Arc<Segment>> {
        let view = self.view();
        let mut by_size: HashMap<u32, Vec<Arc<Segment>>> = HashMap::new();
        for s in view.iter() {
            if s.len() > 64 && s.alive() * 2 < s.len() {
                return vec![s.clone()];
            }
            // Each step is about six times the one before.
            by_size.entry(((s.alive().max(64) as f32 / 64.0).ln() / 1.8) as u32).or_default().push(s.clone());
        }
        let mut full: Vec<_> = by_size.into_iter().filter(|(_, all)| all.len() >= TOGETHER).collect();
        full.sort_by_key(|(size, _)| *size);
        full.into_iter().next().map_or(vec![], |(_, all)| all)
    }

    pub fn merge(&self, old: Vec<Arc<Segment>>) -> Result<()> {
        let id = self.next.fetch_add(1, Relaxed);
        let path = path_of(&self.dir, id);
        let moved = Segment::merge(&old, &path)?;
        let new = Arc::new(Segment::open(&path, id)?);
        let weights = self.weights.read().clone();
        new.weigh(|f| weights.get(&f.key).copied().unwrap_or(0));
        let _one_at_a_time = self.change.lock();
        {
            let mut places = self.places.write();
            for (s, moved) in old.iter().zip(&moved) {
                for (d, &to) in moved.iter().enumerate().filter(|(_, to)| **to != codec::NO_DOC) {
                    // Somebody may have replaced it while we were busy.
                    if s.is_gone(d as u32) {
                        new.remove(to);
                    } else {
                        places.insert(new.facts(to).key, (id, to));
                    }
                }
            }
        }
        new.save_gone()?;
        let mut all = vec![new];
        all.extend(self.view().iter().filter(|s| !old.iter().any(|o| o.id == s.id)).cloned());
        self.save_list(&all)?;
        *self.view.write() = Arc::new(all);
        old.iter().for_each(|s| s.unlink());
        self.version.fetch_add(1, Relaxed);
        Ok(())
    }

    fn maybe_merge(self: &Arc<Self>) {
        if self.merging.swap(true, Relaxed) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            loop {
                let old = me.worth_merging();
                if old.is_empty() {
                    break;
                }
                if let Err(e) = me.merge(old) {
                    eprintln!("could not merge: {e:#}");
                    break;
                }
            }
            me.merging.store(false, Relaxed);
        });
    }
}

fn path_of(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{id:08}.seg"))
}

fn writer(index: Weak<Index>, messages: Receiver<Message>) {
    let mut builder = Builder::default();
    let mut since = Instant::now();
    let take_in = |builder: &mut Builder| {
        if let Some(index) = index.upgrade() {
            if let Err(e) = index.take_in(std::mem::take(builder)) {
                eprintln!("could not write a segment: {e:#}");
            }
            index.maybe_merge();
        }
    };
    loop {
        let wait = if builder.is_empty() { Duration::from_secs(60) } else { SOON.saturating_sub(since.elapsed()) };
        match messages.recv_timeout(wait) {
            Ok(Message::Put(page)) => {
                if builder.is_empty() {
                    since = Instant::now();
                }
                if let Err(e) = builder.add(&page) {
                    eprintln!("{} does not fit in: {e:#}", page.url);
                }
                if builder.weight() > FULL {
                    take_in(&mut builder);
                }
            }
            Ok(Message::Remove(keys)) => {
                // It may still be on its way in.
                take_in(&mut builder);
                if let Some(Err(e)) = index.upgrade().map(|i| i.cross_out(&keys)) {
                    eprintln!("could not remove pages: {e:#}");
                }
            }
            Ok(Message::Flush(done)) => {
                take_in(&mut builder);
                let _ = done.send(());
            }
            Err(RecvTimeoutError::Timeout) => take_in(&mut builder),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}
