//! What the crawler knows: every site, every address it has heard of, and when to go there. In SQLite.

use super::address;
use crate::config::Config;
use crate::index::codec::{put, take};
use crate::text;
use anyhow::Result;
use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use url::Url;

/// `due` is a time. Below this it is a place in the line of pages nobody has been to yet, the smaller the sooner.
const LINE: i64 = 1_000_000;
const DAY: i64 = 86_400;
const NEVER: i64 = 4_102_444_800_000;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Kind {
    #[default]
    Page = 0,
    Feed = 1,
    Sitemap = 2,
}

const WAITING: u8 = 0;
const READ: u8 = 1;
const GONE: u8 = 2;
const REFUSED: u8 = 3;
const MOVED: u8 = 4;
/// Read, but not for the index: it asked us not to, or there is nothing on it.
const LEFT_OUT: u8 = 5;

/// One thing to fetch.
#[derive(Clone, Debug)]
pub struct Job {
    pub id: i64,
    pub host: i64,
    pub key: u64,
    pub url: Url,
    pub kind: Kind,
    pub etag: String,
    pub modified: String,
    /// What was on it last time, in one number.
    pub was: u64,
    pub every: i64,
    pub fails: u32,
    pub in_index: bool,
    pub published: i64,
    pub site: String,
    pub origin: String,
    pub robots: String,
    pub robots_at: i64,
    pub hops: u32,
}

/// An address somebody pointed to.
#[derive(Clone, Debug)]
pub struct Heard {
    pub url: Url,
    pub kind: Kind,
    /// 0 to 1: how much we want to go there.
    pub wish: f32,
    /// What it was called.
    pub text: String,
    pub published: i64,
    pub furniture: bool,
}

#[derive(Debug)]
pub enum Outcome {
    Read { etag: String, modified: String, is: u64, indexed: bool, heard: Vec<Heard>, points_to: Vec<u64> },
    Same,
    Moved(Url),
    Gone,
    Refused,
    /// Something broke. Later, then.
    Failed,
    /// The whole site wants to be left alone for so many seconds.
    Rest(u64),
}

pub struct Report {
    pub job: Job,
    pub outcome: Outcome,
    /// A robots.txt that was fetched on the way.
    pub robots: Option<String>,
    /// Seconds until the next visit.
    pub delay: f64,
}

#[derive(Default)]
struct Counts {
    sites: AtomicU64,
    heard: AtomicU64,
    indexed: AtomicU64,
}

pub struct Store {
    db: Mutex<Connection>,
    blocked: Mutex<HashSet<String>>,
    /// From the list of seeds: `example.com`, or `*.example.com` for everything under it.
    avoid: Mutex<Vec<String>>,
    counts: Counts,
    max_pages: u64,
    per_site: u64,
    hops: u32,
    allow_private: bool,
}

const TABLES: &str = "
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA temp_store = MEMORY;
PRAGMA cache_size = -65536;
CREATE TABLE IF NOT EXISTS hosts (
  id INTEGER PRIMARY KEY, origin TEXT NOT NULL UNIQUE, site TEXT NOT NULL, root TEXT NOT NULL, hops INTEGER NOT NULL,
  pages INTEGER NOT NULL DEFAULT 0, turn INTEGER NOT NULL DEFAULT 0, busy INTEGER NOT NULL DEFAULT 0, fails INTEGER NOT NULL DEFAULT 0,
  next_at INTEGER NOT NULL, rest INTEGER NOT NULL DEFAULT 0, robots TEXT NOT NULL DEFAULT '', robots_at INTEGER NOT NULL DEFAULT 0, delay REAL NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS hosts_next ON hosts(busy, next_at);
CREATE INDEX IF NOT EXISTS hosts_site ON hosts(site);
CREATE INDEX IF NOT EXISTS hosts_root ON hosts(root);
CREATE TABLE IF NOT EXISTS pages (
  id INTEGER PRIMARY KEY, key INTEGER NOT NULL UNIQUE, host INTEGER NOT NULL, url TEXT NOT NULL, kind INTEGER NOT NULL, state INTEGER NOT NULL DEFAULT 0,
  due INTEGER NOT NULL, every INTEGER NOT NULL DEFAULT 0, fetched INTEGER NOT NULL DEFAULT 0, fails INTEGER NOT NULL DEFAULT 0, published INTEGER NOT NULL DEFAULT 0,
  is_now INTEGER NOT NULL DEFAULT 0, etag TEXT NOT NULL DEFAULT '', modified TEXT NOT NULL DEFAULT '', points_to BLOB
);
CREATE INDEX IF NOT EXISTS pages_due ON pages(host, due);
CREATE TABLE IF NOT EXISTS called (target INTEGER NOT NULL, site TEXT NOT NULL, text TEXT NOT NULL, PRIMARY KEY (target, site, text)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS blocked (site TEXT PRIMARY KEY) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS notes (name TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
";

/// The name somebody paid for: example.com of blog.example.com. A guess, but a good one.
pub fn root_of(site: &str) -> String {
    let parts: Vec<&str> = site.split('.').collect();
    let n = parts.len();
    if n <= 2 || site.parse::<std::net::Ipv4Addr>().is_ok() || site.starts_with('[') {
        return site.into();
    }
    let long = if parts[n - 2].len() <= 3 && parts[n - 1].len() == 2 { 3 } else { 2 };
    parts[n - long..].join(".")
}
/// Places where every subdomain is somebody else.
const SHARED: &[&str] = &["github.io", "gitlab.io", "blogspot.com", "wordpress.com", "substack.com", "tumblr.com", "netlify.app", "vercel.app", "pages.dev", "neocities.org", "bearblog.dev", "medium.com", "livejournal.com", "fandom.com", "write.as", "itch.io", "weebly.com", "codeberg.page", "herokuapp.com", "web.app", "dreamwidth.org", "micro.blog"];
const ONE_ROOT: i64 = 300;

const DULL: &[&str] = &["here", "click here", "this", "link", "more", "read more", "learn more", "home", "next", "previous", "prev", "back", "top", "edit", "source", "permalink", "website", "continue reading", "continue reading →", "details", "view", "see more", "→", "»"];

fn origin(url: &Url) -> String {
    url.origin().ascii_serialization()
}

fn line(wish: f32) -> i64 {
    (((1.0 - wish.clamp(0.0, 1.0)) * LINE as f32) as i64).clamp(1, LINE - 1)
}

impl Store {
    pub fn open(path: &Path, config: &Config) -> Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(20))?;
        db.execute_batch(TABLES)?;
        db.set_prepared_statement_cache_capacity(64);
        // Nobody is out there any more after a restart.
        db.execute("UPDATE hosts SET busy = 0 WHERE busy != 0", [])?;
        let blocked = db.prepare("SELECT site FROM blocked")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        let store = Self { db: Mutex::new(db), blocked: Mutex::new(blocked), avoid: Default::default(), counts: Counts::default(), max_pages: config.max_pages, per_site: config.pages_per_site, hops: config.hops, allow_private: config.allow_private };
        store.count()?;
        store.wake_the_line()?;
        Ok(store)
    }

    /// While the index is full nobody is sent to new pages, and sites with nothing else sleep for days. When there is room again they should not.
    fn wake_the_line(&self) -> Result<()> {
        if self.indexed() < self.max_pages {
            let now = chrono::Utc::now().timestamp_millis();
            self.db.lock().execute("UPDATE hosts SET next_at = max(rest, ?1) WHERE next_at > ?1 AND EXISTS (SELECT 1 FROM pages WHERE host = hosts.id AND due BETWEEN 1 AND ?2)", params![now, LINE])?;
        }
        Ok(())
    }

    /// Goes over everything. The numbers are kept up by hand in between.
    pub fn count(&self) -> Result<()> {
        let db = self.db.lock();
        let one = |sql: &str| db.query_row(sql, [], |r| r.get::<_, i64>(0)).map(|n| n as u64);
        self.counts.sites.store(one("SELECT count(DISTINCT site) FROM hosts")?, Relaxed);
        self.counts.heard.store(one("SELECT count(*) FROM pages")?, Relaxed);
        self.counts.indexed.store(one("SELECT count(*) FROM pages WHERE state = 1 AND kind = 0")?, Relaxed);
        Ok(())
    }
    pub fn sites(&self) -> u64 {
        self.counts.sites.load(Relaxed)
    }
    pub fn heard_of(&self) -> u64 {
        self.counts.heard.load(Relaxed)
    }
    pub fn indexed(&self) -> u64 {
        self.counts.indexed.load(Relaxed)
    }

    pub fn note(&self, name: &str) -> Option<String> {
        self.db.lock().query_row("SELECT value FROM notes WHERE name = ?", [name], |r| r.get(0)).optional().ok().flatten()
    }
    pub fn set_note(&self, name: &str, value: &str) -> Result<()> {
        self.db.lock().execute("INSERT INTO notes VALUES (?, ?) ON CONFLICT(name) DO UPDATE SET value = excluded.value", [name, value])?;
        Ok(())
    }

    /// The next things to fetch, each from another site.
    pub fn take(&self, most: usize) -> Result<Vec<Job>> {
        let now = chrono::Utc::now().timestamp_millis();
        let full = self.indexed() >= self.max_pages;
        let mut db = self.db.lock();
        let tx = db.transaction()?;
        let mut jobs = vec![];
        {
            let mut hosts = tx.prepare_cached("SELECT id, origin, site, robots, robots_at, hops, turn FROM hosts WHERE busy = 0 AND next_at <= ? ORDER BY next_at LIMIT ?")?;
            let mut page = tx.prepare_cached("SELECT id, key, url, kind, etag, modified, is_now, every, fails, state, published FROM pages WHERE host = ? AND due BETWEEN ? AND ? ORDER BY due LIMIT 1")?;
            let hosts: Vec<(i64, String, String, String, i64, u32, i64)> =
                hosts.query_map(params![now, most as i64 * 3 + 20], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?.collect::<Result<_, _>>()?;
            for (host, origin, site, robots, robots_at, hops, turn) in hosts {
                if jobs.len() == most {
                    break;
                }
                let new = (1, LINE);
                let old = (LINE + 1, now / 1000);
                // Every fourth visit is to something we know. It may have changed.
                let order = match (full, turn % 4 == 3) {
                    (true, _) => [old, old],
                    (_, true) => [old, new],
                    _ => [new, old],
                };
                let mut found = None;
                for (from, to) in order {
                    found = page
                        .query_row(params![host, from, to], |r| {
                            let url: String = r.get(2)?;
                            Ok(Url::parse(&url).ok().map(|url| -> rusqlite::Result<Job> {
                                Ok(Job {
                                    id: r.get(0)?,
                                    host,
                                    key: r.get::<_, i64>(1)? as u64,
                                    url,
                                    kind: [Kind::Page, Kind::Feed, Kind::Sitemap][r.get::<_, usize>(3)?.min(2)],
                                    etag: r.get(4)?,
                                    modified: r.get(5)?,
                                    was: r.get::<_, i64>(6)? as u64,
                                    every: r.get(7)?,
                                    fails: r.get(8)?,
                                    in_index: r.get::<_, u8>(9)? == READ,
                                    published: r.get(10)?,
                                    site: site.clone(),
                                    origin: origin.clone(),
                                    robots: robots.clone(),
                                    robots_at,
                                    hops,
                                })
                            }))
                        })
                        .optional()?
                        .flatten();
                    if found.is_some() {
                        break;
                    }
                }
                match found.transpose()? {
                    Some(job) => {
                        tx.prepare_cached("UPDATE hosts SET busy = 1, turn = turn + 1 WHERE id = ?")?.execute([host])?;
                        // If we never come back, somebody tries again in an hour.
                        tx.prepare_cached("UPDATE pages SET due = ? WHERE id = ?")?.execute([now / 1000 + 3600, job.id])?;
                        jobs.push(job);
                    }
                    None => {
                        let next: Option<i64> = tx.prepare_cached("SELECT min(due) FROM pages WHERE host = ? AND due > ?")?.query_row([host, LINE], |r| r.get(0))?;
                        tx.prepare_cached("UPDATE hosts SET next_at = ? WHERE id = ?")?.execute([next.map_or(NEVER, |n| (n * 1000).max(now + 1000)), host])?;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(jobs)
    }

    pub fn finish(&self, r: Report) -> Result<()> {
        let now = crate::now();
        let job = &r.job;
        let mut db = self.db.lock();
        let tx = db.transaction()?;
        let mut rest = r.delay.max(0.0) * match job.hops { 0 => 1.0, 1 => 3.0, _ => 8.0 };
        let mut site_fails = false;
        let (day, hour) = (DAY, 3600);
        let least = if job.kind == Kind::Feed { hour / 2 } else { 6 * hour };
        let first = match (job.kind, job.url.path()) {
            (Kind::Feed, _) => hour,
            (Kind::Sitemap, _) => 2 * day,
            (_, "/") => day,
            _ => 10 * day,
        };
        let every = if job.every > 0 { job.every } else { first };
        let slower = (every * 8 / 5).min(if job.kind == Kind::Feed { day } else { 90 * day });
        let state = |state: u8, due: i64, every: i64, fails: u32| -> Result<()> {
            let was: u8 = tx.prepare_cached("SELECT state FROM pages WHERE id = ?")?.query_row([job.id], |r| r.get(0)).optional()?.unwrap_or(GONE);
            if job.kind == Kind::Page && (was == READ) != (state == READ) {
                if state == READ { self.counts.indexed.fetch_add(1, Relaxed) } else { self.counts.indexed.fetch_sub(1, Relaxed) };
            }
            tx.prepare_cached("UPDATE pages SET state = ?, due = ?, every = ?, fails = ? WHERE id = ?")?.execute(params![state, due, every, fails, job.id])?;
            Ok(())
        };
        match r.outcome {
            Outcome::Read { etag, modified, is, indexed, heard, points_to } => {
                let same = job.was == is;
                let every = match (job.every > 0, same) {
                    (false, _) => first,
                    (_, true) => slower,
                    (_, false) => (every / 2).max(least),
                };
                state(if indexed { READ } else { LEFT_OUT }, now + every, every, 0)?;
                let mut blob = vec![];
                let mut points_to = points_to;
                points_to.sort_unstable();
                points_to.dedup();
                let mut last = 0;
                for p in points_to {
                    put(&mut blob, p - last);
                    last = p;
                }
                tx.prepare_cached("UPDATE pages SET fetched = ?, etag = ?, modified = ?, is_now = ?, points_to = ? WHERE id = ?")?.execute(params![now, etag, modified, is as i64, blob, job.id])?;
                for h in &heard {
                    self.hear(&tx, h, Some((&job.site, job.hops, job.key)))?;
                }
            }
            Outcome::Same => {
                state(if job.in_index || job.kind != Kind::Page { READ } else { LEFT_OUT }, now + slower, slower, 0)?;
                tx.prepare_cached("UPDATE pages SET fetched = ? WHERE id = ?")?.execute([now, job.id])?;
            }
            Outcome::Moved(to) if address::key(&to) == job.key && job.fails < 5 => {
                // The same page by another name: with an s, without the www.
                if let Some(host) = self.host(&tx, &to, &job.site, job.hops)? {
                    state(WAITING, 1, every, job.fails + 1)?;
                    tx.prepare_cached("UPDATE pages SET host = ?, url = ? WHERE id = ?")?.execute(params![host, to.as_str(), job.id])?;
                    self.wake(&tx, host)?;
                }
            }
            Outcome::Moved(to) => {
                state(MOVED, now + 60 * day, 60 * day, 0)?;
                let heard = Heard { url: to, kind: job.kind, wish: 0.97, text: String::new(), published: job.published, furniture: false };
                self.hear(&tx, &heard, Some((&job.site, job.hops.saturating_sub(1), job.key)))?;
            }
            Outcome::Gone => state(GONE, now + ((30 * day) << job.fails.min(4)), every, job.fails + 1)?,
            Outcome::Refused => state(REFUSED, now + 30 * day, every, 0)?,
            Outcome::Failed => {
                site_fails = true;
                let was = if job.in_index { READ } else { WAITING };
                // A page that was there stays there for a while. Servers have bad days.
                let gone = job.fails >= 6;
                state(if gone { GONE } else { was }, now + (hour << job.fails.min(9)), every, job.fails + 1)?;
            }
            Outcome::Rest(seconds) => {
                site_fails = true;
                let was = if job.in_index { READ } else { WAITING };
                state(was, if was == READ { now + day } else { line(0.9) }, every, job.fails)?;
                rest = rest.max(seconds.clamp(30, 7 * 86_400) as f64);
            }
        }
        let fails: i64 = tx.prepare_cached("SELECT fails FROM hosts WHERE id = ?")?.query_row([job.host], |r| r.get(0)).optional()?.unwrap_or(0);
        // A site that keeps failing is asked less and less often.
        if site_fails && fails > 2 {
            rest = rest.max(30.0 * f64::powi(2.0, fails.min(14) as i32));
        }
        let until = chrono::Utc::now().timestamp_millis() + (rest * 1000.0) as i64;
        tx.prepare_cached("UPDATE hosts SET busy = 0, rest = ?1, next_at = ?1, fails = ?2, delay = ?3 WHERE id = ?4")?.execute(params![until, if site_fails { fails + 1 } else { 0 }, r.delay, job.host])?;
        if let Some(robots) = r.robots {
            tx.prepare_cached("UPDATE hosts SET robots = ?, robots_at = ? WHERE id = ?")?.execute(params![robots, now, job.host])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Finds the site of an address, or takes it in. `None` when it is too far away, or not welcome.
    fn host(&self, tx: &Transaction, url: &Url, from_site: &str, from_hops: u32) -> Result<Option<i64>> {
        let origin = origin(url);
        let site = address::site(url);
        if self.unwanted(&site) {
            return Ok(None);
        }
        let root = root_of(&site);
        let near = from_site == site || root_of(from_site) == root && !SHARED.contains(&root.as_str());
        let hops = if near { from_hops } else { from_hops + 1 };
        let known: Option<(i64, u32, i64)> = tx.prepare_cached("SELECT id, hops, pages FROM hosts WHERE origin = ?")?.query_row([&origin], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
        if let Some((id, was, _)) = known {
            if hops < was {
                tx.prepare_cached("UPDATE hosts SET hops = ? WHERE id = ?")?.execute(params![hops, id])?;
            }
            return Ok(Some(id));
        }
        if hops > self.hops || (!self.allow_private && address::is_private_url(url)) {
            return Ok(None);
        }
        // Names for nothing make endless webs of sites.
        let mates: i64 = tx.prepare_cached("SELECT count(*) FROM (SELECT 1 FROM hosts WHERE root = ? LIMIT 300)")?.query_row([&root], |r| r.get(0))?;
        if mates >= ONE_ROOT && hops > 0 {
            return Ok(None);
        }
        let new_site = tx.prepare_cached("SELECT 1 FROM hosts WHERE site = ? LIMIT 1")?.query_row([&site], |_| Ok(())).optional()?.is_none();
        tx.prepare_cached("INSERT INTO hosts (origin, site, root, hops, next_at) VALUES (?, ?, ?, ?, ?)")?.execute(params![origin, site, root, hops, chrono::Utc::now().timestamp_millis()])?;
        if new_site {
            self.counts.sites.fetch_add(1, Relaxed);
        }
        Ok(Some(tx.last_insert_rowid()))
    }

    /// There is something to do on this site. Not before it has had its rest, though.
    fn wake(&self, tx: &Transaction, host: i64) -> Result<()> {
        let now = chrono::Utc::now().timestamp_millis();
        tx.prepare_cached("UPDATE hosts SET next_at = min(next_at, max(rest, ?)) WHERE id = ?")?.execute([now, host])?;
        Ok(())
    }

    fn hear(&self, tx: &Transaction, h: &Heard, from: Option<(&str, u32, u64)>) -> Result<bool> {
        let key = address::key(&h.url);
        let (from_site, from_hops) = match from {
            Some((_, _, this)) if this == key => return Ok(false),
            Some((site, hops, _)) => (site.to_string(), hops),
            None => (address::site(&h.url), 0),
        };
        let site = address::site(&h.url);
        let elsewhere = site != from_site;
        let text = h.text.trim();
        if (elsewhere || !h.furniture) && (2..=90).contains(&text.chars().count()) && !DULL.contains(&text.to_lowercase().as_str()) && !text.starts_with("http") {
            tx.prepare_cached("INSERT OR IGNORE INTO called VALUES (?, ?, ?)")?.execute(params![key as i64, from_site, text])?;
        }
        if h.kind == Kind::Page && !address::worth_it(&h.url) {
            return Ok(false);
        }
        let known: Option<(i64, i64)> = tx.prepare_cached("SELECT id, due FROM pages WHERE key = ?")?.query_row([key as i64], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let wish = (h.wish + if elsewhere { 0.1 } else { 0.0 }).min(1.0);
        if let Some((id, due)) = known {
            if due < LINE && (!h.furniture || elsewhere) {
                // The more often we hear of it, the sooner we go.
                tx.prepare_cached("UPDATE pages SET due = ?, published = max(published, ?) WHERE id = ?")?.execute(params![(due * 95 / 100).min(line(wish)).max(1), h.published, id])?;
            }
            return Ok(false);
        }
        if self.heard_of() > self.max_pages.saturating_mul(8) && from.is_some() {
            return Ok(false);
        }
        // What is there with an s is not asked for without.
        let mut url = h.url.clone();
        if url.scheme() == "http" && url.port().is_none() {
            let mut safe = url.clone();
            let _ = safe.set_scheme("https");
            if tx.prepare_cached("SELECT 1 FROM hosts WHERE origin = ?")?.query_row([origin(&safe)], |_| Ok(())).optional()?.is_some() {
                url = safe;
            }
        }
        let Some(host) = self.host(tx, &url, &from_site, from_hops)? else { return Ok(false) };
        let pages: i64 = tx.prepare_cached("SELECT pages FROM hosts WHERE id = ?")?.query_row([host], |r| r.get(0))?;
        if pages as u64 >= self.per_site && from.is_some() {
            return Ok(false);
        }
        tx.prepare_cached("INSERT INTO pages (key, host, url, kind, due, published) VALUES (?, ?, ?, ?, ?, ?)")?.execute(params![key as i64, host, url.as_str(), h.kind as u8, line(wish), h.published])?;
        tx.prepare_cached("UPDATE hosts SET pages = pages + 1 WHERE id = ?")?.execute([host])?;
        self.counts.heard.fetch_add(1, Relaxed);
        self.wake(tx, host)?;
        Ok(true)
    }

    /// Somewhere to begin. Goes straight to the front of the line.
    pub fn begin(&self, urls: &[Url]) -> Result<usize> {
        let mut db = self.db.lock();
        let tx = db.transaction()?;
        let mut new = 0;
        for url in urls {
            self.blocked.lock().remove(&address::site(url));
            tx.execute("DELETE FROM blocked WHERE site = ?", [address::site(url)])?;
            let heard = Heard { url: url.clone(), kind: Kind::Page, wish: 1.0, text: String::new(), published: 0, furniture: false };
            new += usize::from(self.hear(&tx, &heard, None)?);
            tx.execute("UPDATE hosts SET hops = 0 WHERE site = ?", [address::site(url)])?;
        }
        tx.commit()?;
        Ok(new)
    }

    /// A page that was brought by somebody else: as if we had just come back from it.
    pub fn adopt(&self, url: &Url) -> Result<Option<Job>> {
        let key = address::key(url);
        let site = address::site(url);
        let mut db = self.db.lock();
        let tx = db.transaction()?;
        // As far out as we go: we keep it fresh, but do not start from here.
        let Some(host) = self.host(&tx, url, &site, self.hops)? else { return Ok(None) };
        let known = tx.prepare_cached("SELECT id, state, is_now FROM pages WHERE key = ?")?.query_row([key as i64], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, u8>(1)?, r.get::<_, i64>(2)?))).optional()?;
        let (id, state, was) = match known {
            Some(k) => k,
            None => {
                tx.prepare_cached("INSERT INTO pages (key, host, url, kind, due) VALUES (?, ?, ?, 0, ?)")?.execute(params![key as i64, host, url.as_str(), crate::now() + 3600])?;
                let id = tx.last_insert_rowid();
                tx.prepare_cached("UPDATE hosts SET pages = pages + 1 WHERE id = ?")?.execute([host])?;
                self.counts.heard.fetch_add(1, Relaxed);
                (id, WAITING, 0)
            }
        };
        tx.commit()?;
        Ok(Some(Job {
            id,
            host,
            key,
            url: url.clone(),
            kind: Kind::Page,
            etag: String::new(),
            modified: String::new(),
            was: was as u64,
            every: 0,
            fails: 0,
            in_index: state == READ,
            published: 0,
            site,
            origin: origin(url),
            robots: String::new(),
            robots_at: 1,
            hops: self.hops,
        }))
    }

    /// Goes to a page again right away.
    pub fn again(&self, key: u64) -> Result<bool> {
        let mut db = self.db.lock();
        let tx = db.transaction()?;
        let host: Option<i64> = tx.query_row("SELECT host FROM pages WHERE key = ?", [key as i64], |r| r.get(0)).optional()?;
        if let Some(host) = host {
            tx.execute("UPDATE pages SET due = 1, etag = '', modified = '', is_now = 0 WHERE key = ?", [key as i64])?;
            self.wake(&tx, host)?;
        }
        tx.commit()?;
        Ok(host.is_some())
    }

    pub fn unwanted(&self, site: &str) -> bool {
        self.blocked.lock().contains(site) || self.avoid.lock().iter().any(|a| a.strip_prefix('*').map_or(a == site, |end| site.ends_with(end)))
    }

    /// Sites to leave alone from now on. Gives back the keys of pages that have to go.
    pub fn set_avoid(&self, avoid: Vec<String>) -> Result<Vec<u64>> {
        *self.avoid.lock() = avoid;
        let sites: Vec<String> = self.db.lock().prepare("SELECT DISTINCT site FROM hosts")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        let mut keys = vec![];
        for site in sites.iter().filter(|s| self.unwanted(s)) {
            keys.extend(self.forget(site)?);
        }
        if !keys.is_empty() {
            self.count()?;
        }
        Ok(keys)
    }

    /// Everything of a site out, and never again. Gives back the keys of its pages.
    pub fn block(&self, site: &str) -> Result<Vec<u64>> {
        let keys = self.forget(site)?;
        self.db.lock().execute("INSERT OR IGNORE INTO blocked VALUES (?)", [site])?;
        self.blocked.lock().insert(site.into());
        self.count()?;
        Ok(keys)
    }

    fn forget(&self, site: &str) -> Result<Vec<u64>> {
        let mut db = self.db.lock();
        let tx = db.transaction()?;
        let keys: Vec<u64> = tx.prepare("SELECT key FROM pages WHERE host IN (SELECT id FROM hosts WHERE site = ?)")?.query_map([site], |r| r.get::<_, i64>(0).map(|k| k as u64))?.collect::<Result<_, _>>()?;
        tx.execute("DELETE FROM pages WHERE host IN (SELECT id FROM hosts WHERE site = ?)", [site])?;
        tx.execute("DELETE FROM hosts WHERE site = ?", [site])?;
        tx.execute("DELETE FROM called WHERE site = ?", [site])?;
        tx.commit()?;
        Ok(keys)
    }

    /// What others call a page, the most common first.
    pub fn called(&self, key: u64) -> Result<Vec<String>> {
        let db = self.db.lock();
        let mut q = db.prepare_cached("SELECT min(text) FROM (SELECT text FROM called WHERE target = ? LIMIT 400) GROUP BY lower(text) ORDER BY count(*) DESC, length(min(text)) LIMIT 14")?;
        Ok(q.query_map([key as i64], |r| r.get(0))?.collect::<Result<_, _>>()?)
    }

    /// How a site is doing: pages known, pages read, seconds between visits, when next, whether it wants us at all.
    pub fn about(&self, site: &str) -> Result<Option<About>> {
        let db = self.db.lock();
        let found = db
            .prepare_cached("SELECT sum(pages), max(delay), min(next_at), max(robots_at), min(hops), group_concat(robots, char(10)), group_concat(id) FROM hosts WHERE site = ?")?
            .query_row([site], |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<f64>>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, Option<u32>>(4)?, r.get::<_, Option<String>>(5)?)))?;
        let (Some(heard), delay, next, robots_at, hops, robots) = found else { return Ok(None) };
        Ok(Some(About { heard: heard as u64, delay: delay.unwrap_or(0.0), next: next.filter(|n| *n < NEVER).map_or(0, |n| n / 1000), robots_at: robots_at.unwrap_or(0), hops: hops.unwrap_or(0), robots: robots.unwrap_or_default() }))
    }

    /// Who points to whom: key, site, and the keys it points to.
    pub fn graph(&self, mut each: impl FnMut(u64, u64, &[u64])) -> Result<()> {
        let db = self.db.lock();
        let mut q = db.prepare("SELECT p.key, h.site, p.points_to FROM pages p JOIN hosts h ON h.id = p.host WHERE p.state = 1 AND p.kind = 0")?;
        let mut rows = q.query([])?;
        let mut to = vec![];
        while let Some(r) = rows.next()? {
            to.clear();
            if let Ok(mut blob) = r.get_ref(2)?.as_blob() {
                let mut last = 0;
                while !blob.is_empty() {
                    last += take(&mut blob);
                    to.push(last);
                }
            }
            each(r.get::<_, i64>(0)? as u64, text::hash(r.get_ref(1)?.as_str()?), &to);
        }
        Ok(())
    }

    /// Sites that point to this one.
    pub fn pointing_to(&self, keys: &[u64], site: &str, most: usize) -> Result<Vec<String>> {
        let db = self.db.lock();
        let mut q = db.prepare_cached("SELECT DISTINCT site FROM called WHERE target = ? AND site != ? LIMIT 40")?;
        let mut all: std::collections::HashMap<String, u32> = Default::default();
        for key in keys.iter().take(200) {
            for s in q.query_map(params![*key as i64, site], |r| r.get::<_, String>(0))? {
                *all.entry(s?).or_default() += 1;
            }
        }
        let mut all: Vec<_> = all.into_iter().collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        Ok(all.into_iter().take(most).map(|a| a.0).collect())
    }
}

#[derive(Debug, serde::Serialize)]
pub struct About {
    pub heard: u64,
    pub delay: f64,
    pub next: i64,
    pub robots_at: i64,
    pub hops: u32,
    #[serde(skip)]
    pub robots: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(hops: u32, per_site: u64) -> (Store, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let config = Config { hops, pages_per_site: per_site, max_pages: 1000, ..Config::from_env() };
        (Store::open(&dir.path().join("c.db"), &config).unwrap(), dir)
    }
    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }
    fn heard(url: &str) -> Heard {
        Heard { url: u(url), kind: Kind::Page, wish: 0.5, text: "A page".into(), published: 0, furniture: false }
    }
    fn read(job: Job, heard: Vec<Heard>) -> Report {
        Report { job, outcome: Outcome::Read { etag: String::new(), modified: String::new(), is: 7, indexed: true, heard, points_to: vec![3, 1, 2] }, robots: None, delay: 0.0 }
    }

    #[test]
    fn one_visit_at_a_time_and_then_a_rest() {
        let (s, _dir) = store(1, 100);
        assert_eq!(s.begin(&[u("https://a.example/"), u("https://a.example/x"), u("https://b.example/")]).unwrap(), 3);
        let jobs = s.take(10).unwrap();
        assert_eq!(jobs.len(), 2);
        assert!(s.take(10).unwrap().is_empty());
        let a = jobs.into_iter().find(|j| j.site == "a.example").unwrap();
        s.finish(Report { delay: 30.0, ..read(a, vec![heard("https://a.example/y")]) }).unwrap();
        // New pages do not shorten the rest.
        assert!(s.take(10).unwrap().is_empty());
        assert_eq!((s.indexed(), s.heard_of(), s.sites()), (1, 4, 2));
    }

    #[test]
    fn not_too_far_and_not_too_much() {
        let (s, _dir) = store(1, 3);
        s.begin(&[u("https://a.example/")]).unwrap();
        let job = s.take(1).unwrap().remove(0);
        s.finish(read(job, vec![heard("https://a.example/1"), heard("https://a.example/2"), heard("https://a.example/3"), heard("https://b.example/"), heard("http://10.0.0.1/"), heard("https://blog.a.example/")])).unwrap();
        // Three of a, one of b, one of the blog next door. Not the fourth of a, and not somebody's router.
        assert_eq!(s.heard_of(), 5);
        let jobs = s.take(10).unwrap();
        let b = jobs.into_iter().find(|j| j.site == "b.example").unwrap();
        assert_eq!(b.hops, 1);
        s.finish(read(b, vec![heard("https://c.example/")])).unwrap();
        assert_eq!(s.sites(), 3);
        assert_eq!(s.called(address::key(&u("https://b.example/"))).unwrap(), ["A page"]);
    }

    #[test]
    fn moving_house() {
        let (s, _dir) = store(0, 10);
        s.begin(&[u("http://www.a.example/")]).unwrap();
        let job = s.take(1).unwrap().remove(0);
        s.finish(Report { job, outcome: Outcome::Moved(u("https://a.example/")), robots: None, delay: 0.0 }).unwrap();
        let job = s.take(1).unwrap().remove(0);
        assert_eq!((job.url.as_str(), s.heard_of()), ("https://a.example/", 1));
        s.finish(Report { job, outcome: Outcome::Moved(u("https://a.example/home")), robots: None, delay: 0.0 }).unwrap();
        assert_eq!(s.take(1).unwrap()[0].url.as_str(), "https://a.example/home");
    }

    #[test]
    fn blocked_is_blocked() {
        let (s, _dir) = store(3, 10);
        s.begin(&[u("https://a.example/"), u("https://b.example/")]).unwrap();
        assert_eq!(s.block("b.example").unwrap(), [address::key(&u("https://b.example/"))]);
        let job = s.take(5).unwrap().remove(0);
        s.finish(read(job, vec![heard("https://b.example/again")])).unwrap();
        assert_eq!(s.heard_of(), 1);
        assert_eq!(s.begin(&[u("https://b.example/")]).unwrap(), 1);
    }

    #[test]
    fn places_to_avoid() {
        let (s, _dir) = store(3, 10);
        s.begin(&[u("https://a.example/"), u("https://x.b.example/"), u("https://b.example/")]).unwrap();
        assert_eq!(s.set_avoid(vec!["*.b.example".into()]).unwrap().len(), 1);
        assert_eq!((s.sites(), s.begin(&[u("https://y.b.example/")]).unwrap()), (2, 0));
    }

    #[test]
    fn more_room() {
        let (mut s, dir) = store(3, 10);
        s.max_pages = 0;
        s.begin(&[u("https://a.example/")]).unwrap();
        assert!(s.take(5).unwrap().is_empty());
        s.max_pages = 10;
        assert!(s.take(5).unwrap().is_empty(), "asleep until somebody looks again");
        drop(s);
        let s = Store::open(&dir.path().join("c.db"), &Config { max_pages: 10, ..Config::from_env() }).unwrap();
        assert_eq!(s.take(5).unwrap().len(), 1);
    }

    #[test]
    fn roots() {
        for (s, r) in [("example.com", "example.com"), ("a.b.example.com", "example.com"), ("www2.shop.co.uk", "shop.co.uk"), ("1.2.3.4", "1.2.3.4"), ("localhost", "localhost")] {
            assert_eq!(root_of(s), r);
        }
    }
}
