//! Goes around the web and brings back what it finds.
//!
//! One visit at a time for each site, with a pause after it. robots.txt is read before anything else, and what it says goes.

pub mod address;
pub mod feeds;
pub mod fetch;
pub mod robots;
pub mod store;

use crate::config::Config;
use crate::index::Index;
use crate::page::{self, Block, Page};
use crate::text;
use anyhow::Result;
use fetch::{Fetcher, Got, decode};
use robots::Robots;
use serde::Serialize;
use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Duration;
use store::{Heard, Job, Kind, Outcome, Report, Store};
use tokio::sync::{Semaphore, broadcast};
use tokio::time::{Instant, sleep};
use url::Url;

const PAGE: usize = 4 << 20;
const LIST: usize = 24 << 20;
const ROBOTS: usize = 512 << 10;

/// Something the crawler just did, for whoever is watching.
#[derive(Clone, Debug, Serialize)]
pub struct Event {
    pub what: &'static str,
    pub site: String,
    pub url: String,
    pub title: String,
    pub at: i64,
}

pub struct Crawler {
    config: Config,
    pub store: Store,
    index: Arc<Index>,
    fetcher: Fetcher,
    pub events: broadcast::Sender<Event>,
    /// The last few, for whoever comes in late.
    pub latest: parking_lot::Mutex<VecDeque<Event>>,
    pub paused: AtomicBool,
    pub out_now: AtomicU64,
    pub fetched: AtomicU64,
    pub bytes: AtomicU64,
    /// Pages read in each of the last sixty minutes.
    minutes: parking_lot::Mutex<VecDeque<(i64, u32)>>,
}

impl Crawler {
    pub fn new(config: &Config, index: Arc<Index>) -> Result<Arc<Self>> {
        let store = Store::open(&config.data.join("crawl.db"), config)?;
        let paused = AtomicBool::new(store.note("paused").is_some_and(|p| p == "yes"));
        Ok(Arc::new(Self {
            fetcher: Fetcher::new(config)?,
            config: config.clone(),
            store,
            index,
            events: broadcast::channel(256).0,
            latest: Default::default(),
            paused,
            out_now: Default::default(),
            fetched: Default::default(),
            bytes: Default::default(),
            minutes: Default::default(),
        }))
    }

    pub fn pause(&self, paused: bool) -> Result<()> {
        self.paused.store(paused, Relaxed);
        self.store.set_note("paused", if paused { "yes" } else { "no" })
    }

    /// How many pages in each of the last sixty minutes, the current one last.
    pub fn minutes(&self) -> Vec<u32> {
        let now = crate::now() / 60;
        let all = self.minutes.lock();
        (0..60).map(|i| all.iter().find(|m| m.0 == now - 59 + i).map_or(0, |m| m.1)).collect()
    }

    fn say(&self, what: &'static str, job: &Job, title: &str) {
        let now = crate::now();
        self.fetched.fetch_add(1, Relaxed);
        {
            let mut all = self.minutes.lock();
            match all.back_mut().filter(|m| m.0 == now / 60) {
                Some(m) => m.1 += 1,
                None => all.push_back((now / 60, 1)),
            }
            if all.len() > 61 {
                all.pop_front();
            }
        }
        let event = Event { what, site: job.site.clone(), url: job.url.to_string(), title: title.chars().take(120).collect(), at: now };
        let mut latest = self.latest.lock();
        latest.push_back(event.clone());
        if latest.len() > 40 {
            latest.pop_front();
        }
        let _ = self.events.send(event);
    }

    /// Reads the list of places to begin with. A minus in front makes it a place to stay away from.
    pub fn read_seeds(&self, file: &Path) -> Result<usize> {
        let text = std::fs::read_to_string(file)?;
        let lines: Vec<&str> = text.lines().map(|l| l.split(" #").next().unwrap_or("").trim()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        let avoid = lines.iter().filter_map(|l| l.strip_prefix('-')).map(|l| l.trim().trim_start_matches("www.").trim_end_matches('/').to_lowercase()).collect();
        let gone = self.store.set_avoid(avoid)?;
        if !gone.is_empty() {
            self.index.remove(gone);
        }
        self.store.begin(&lines.iter().filter(|l| !l.starts_with('-')).filter_map(|l| parse(l)).collect::<Vec<_>>())
    }

    pub async fn run(self: Arc<Self>) {
        let slots = Arc::new(Semaphore::new(self.config.workers));
        // Reading pages is work for the processor, and it has better things to do as well.
        let readers = Arc::new(Semaphore::new(std::thread::available_parallelism().map_or(2, |n| n.get()).max(2) - 1));
        loop {
            if self.paused.load(Relaxed) {
                sleep(Duration::from_millis(500)).await;
                continue;
            }
            let Ok(one) = slots.clone().acquire_owned().await else { return };
            drop(one);
            let free = slots.available_permits();
            let me = self.clone();
            let jobs = match tokio::task::spawn_blocking(move || me.store.take(free)).await {
                Ok(Ok(jobs)) => jobs,
                e => {
                    eprintln!("the crawler does not know where to go: {:?}", e.map(|r| r.map(|_| ())));
                    sleep(Duration::from_secs(5)).await;
                    continue;
                }
            };
            let enough = jobs.len() == free;
            for job in jobs {
                let Ok(slot) = slots.clone().acquire_owned().await else { return };
                let (me, readers) = (self.clone(), readers.clone());
                me.out_now.fetch_add(1, Relaxed);
                tokio::spawn(async move {
                    let report = me.visit(job, &readers).await;
                    let you = me.clone();
                    if let Ok(Err(e)) = tokio::task::spawn_blocking(move || you.store.finish(report)).await {
                        eprintln!("could not write down a visit: {e:#}");
                    }
                    me.out_now.fetch_sub(1, Relaxed);
                    drop(slot);
                });
            }
            if !enough {
                sleep(Duration::from_millis(150)).await;
            }
        }
    }

    /// Asks for a robots.txt, following it around if it has moved.
    async fn robots(&self, origin: &str) -> Result<String, u64> {
        let Ok(mut url) = Url::parse(origin).and_then(|o| o.join("/robots.txt")) else { return Err(86_400) };
        for _ in 0..5 {
            match self.fetcher.get(&url, "text/plain, */*;q=0.5", "", "", ROBOTS).await {
                Ok(Got::Page { body, kind, .. }) => return Ok(if kind.contains("html") { String::new() } else { decode(&body, &kind) }),
                Ok(Got::Moved(to)) => url = to,
                // No such file means no such wishes. A broken server means we do not know them.
                Ok(Got::No { status: 429 | 500.., wait }) => return Err(wait.unwrap_or(3600)),
                Ok(_) => return Ok(String::new()),
                Err(_) => return Err(1800),
            }
        }
        Ok(String::new())
    }

    async fn visit(self: &Arc<Self>, mut job: Job, readers: &Semaphore) -> Report {
        let mut fresh = None;
        let mut robots = Robots::parse(&job.robots, &self.config.bot());
        if job.robots_at < crate::now() - 86_400 {
            match self.robots(&job.origin).await {
                Ok(text) => {
                    robots = Robots::parse(&text, &self.config.bot());
                    fresh = Some(text);
                    sleep(Duration::from_secs_f64(self.pause_for(&robots).min(5.0))).await;
                }
                // What it said yesterday will do for a week.
                Err(_) if job.robots_at > crate::now() - 7 * 86_400 => {}
                Err(wait) => {
                    self.say("failed", &job, "");
                    return Report { job, outcome: Outcome::Rest(wait), robots: None, delay: self.config.delay };
                }
            }
        }
        let started = Instant::now();
        let first_time = job.robots_at == 0;
        let (what, title, mut outcome) = match self.look(&mut job, &robots, readers).await {
            Ok(x) => x,
            Err(_) => ("failed", String::new(), Outcome::Failed),
        };
        if let (true, Outcome::Read { heard, .. }) = (first_time, &mut outcome) {
            heard.extend(self.sitemaps(&job, &robots));
        }
        self.say(what, &job, &title);
        // Who is slow is probably busy.
        let delay = self.pause_for(&robots).max(started.elapsed().as_secs_f64().min(20.0) * 0.8 * f64::from(self.config.delay > 0.0));
        Report { job, outcome, robots: fresh, delay }
    }

    fn pause_for(&self, robots: &Robots) -> f64 {
        robots.delay.unwrap_or(0.0).min(3600.0).max(self.config.delay)
    }

    fn sitemaps(&self, job: &Job, robots: &Robots) -> Vec<Heard> {
        let mut all: Vec<Url> = robots.sitemaps.iter().take(20).filter_map(|s| job.url.join(s).ok()).collect();
        if all.is_empty() {
            all.extend(job.url.join("/sitemap.xml"));
        }
        all.iter().filter_map(address::tidy).map(|url| Heard { url, kind: Kind::Sitemap, wish: 0.97, text: String::new(), published: 0, furniture: true }).collect()
    }

    async fn look(self: &Arc<Self>, job: &mut Job, robots: &Robots, readers: &Semaphore) -> Result<(&'static str, String, Outcome)> {
        let (accept, most) = match job.kind {
            Kind::Page => ("text/html,application/xhtml+xml,text/plain;q=0.7", PAGE),
            _ => ("application/rss+xml,application/atom+xml,application/xml,text/xml;q=0.9,*/*;q=0.5", LIST),
        };
        let nothing = String::new;
        for _ in 0..5 {
            let path = job.url.query().map_or(job.url.path().to_string(), |q| format!("{}?{q}", job.url.path()));
            if !robots.allows(&path) {
                self.drop_from_index(job);
                return Ok(("refused", nothing(), Outcome::Refused));
            }
            let got = self.fetcher.get(&job.url, accept, &job.etag, &job.modified, most).await?;
            return Ok(match got {
                // Around the corner on the same site: on we go. Anywhere else is another visit, with other rules.
                Got::Moved(to) if to.origin() == job.url.origin() && address::key(&to) == job.key && to != job.url => {
                    job.url = to;
                    continue;
                }
                Got::Moved(to) => {
                    if address::key(&to) != job.key {
                        self.drop_from_index(job);
                    }
                    ("moved", nothing(), Outcome::Moved(to))
                }
                Got::Same => ("same", nothing(), Outcome::Same),
                Got::No { status: 429 | 503, wait } => ("waiting", nothing(), Outcome::Rest(wait.unwrap_or(600))),
                Got::No { status: 500.., .. } => ("failed", nothing(), Outcome::Failed),
                Got::No { .. } => {
                    self.drop_from_index(job);
                    ("gone", nothing(), Outcome::Gone)
                }
                Got::Page { body, kind, etag, modified, robots } => {
                    self.bytes.fetch_add(body.len() as u64, Relaxed);
                    let _reading = readers.acquire().await?;
                    let (me, job) = (self.clone(), job.clone());
                    tokio::task::spawn_blocking(move || me.read(&job, &body, &kind, etag, modified, &robots)).await??
                }
            });
        }
        Ok(("failed", nothing(), Outcome::Failed))
    }

    /// Takes in a page that somebody else has fetched.
    pub fn adopt(&self, url: &Url, body: &[u8], kind: &str) -> Result<bool> {
        let Some(job) = self.store.adopt(url)? else { return Ok(false) };
        let (_, _, outcome) = self.read(&job, body, kind, String::new(), String::new(), "")?;
        let kept = matches!(outcome, Outcome::Read { indexed: true, .. });
        self.store.finish(Report { job, outcome, robots: None, delay: self.config.delay })?;
        Ok(kept)
    }

    fn drop_from_index(&self, job: &Job) {
        if job.in_index {
            self.index.remove(vec![job.key]);
        }
    }

    fn read(&self, job: &Job, body: &[u8], kind: &str, etag: String, modified: String, said: &str) -> Result<(&'static str, String, Outcome)> {
        if job.kind != Kind::Page {
            return self.read_list(job, body, kind, etag, modified);
        }
        let plain = kind.starts_with("text/plain");
        if !(plain || kind.contains("html") || kind.is_empty()) {
            self.drop_from_index(job);
            return Ok(("refused", String::new(), Outcome::Refused));
        }
        let text = decode(body, kind);
        let mut found = if plain { read_plain(&text, &job.url) } else { page::read(&text, &job.url) };
        found.asked(&page::robots_says(said));
        // The page is only another way to get to a page.
        if let Some(to) = found.refresh.take().or(found.canonical.take()).filter(|to| address::key(to) != job.key && store::root_of(&address::site(to)) == store::root_of(&job.site)) {
            self.drop_from_index(job);
            return Ok(("moved", found.page.title, Outcome::Moved(to)));
        }
        let mut page = std::mem::take(&mut found.page);
        page.fetched = crate::now();
        if page.published == 0 {
            page.published = job.published;
        }
        let title = crate::search::vocab::name_of(&page.title, &page.site_name, &job.site, false).to_string();
        page.called = self.store.called(job.key)?;
        let page = page.settle();
        let foreign = !self.config.langs.is_empty() && !page.lang.is_empty() && !self.config.langs.contains(&page.lang);
        let words: usize = page.blocks.iter().map(|b| b.text.split_whitespace().count()).sum();
        let empty = page.title.is_empty() && words < 30 || words < 5 && page.description.is_empty();
        let keep = !found.no_index && !foreign && !empty && !is_a_door(&page.title, words);
        let is = text::hash(&format!("{}\n{}\n{}", page.title, page.description, page.blocks.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join("\n")));
        let same = is == job.was && job.in_index;
        let what = match (keep, same, job.in_index) {
            (false, ..) => "left out",
            (_, true, _) => "same",
            (_, _, true) => "changed",
            _ => "new",
        };
        if keep && !same {
            self.index.put(page);
        } else if !keep {
            self.drop_from_index(job);
        }
        if found.no_follow || foreign {
            found.links.clear();
        }
        let points_to = {
            let mut seen = HashSet::new();
            let elsewhere = |l: &page::Link| address::site(&l.to) != job.site;
            let (out, home): (Vec<_>, Vec<_>) = found.links.iter().filter(|l| !l.furniture || elsewhere(l)).partition(|l| elsewhere(l));
            out.into_iter().chain(home).map(|l| address::key(&l.to)).filter(|k| *k != job.key && seen.insert(*k)).take(150).collect()
        };
        let mut heard: Vec<Heard> = found.links.into_iter().map(|l| Heard { wish: wish(&l.to, l.furniture), url: l.to, kind: Kind::Page, text: l.text, published: 0, furniture: l.furniture }).collect();
        // The feed of the front page is the one that matters.
        if job.url.path() == "/" || job.hops == 0 {
            heard.extend(found.feeds.into_iter().take(2).filter(|f| address::site(f) == job.site).map(|url| Heard { url, kind: Kind::Feed, wish: 0.96, text: String::new(), published: 0, furniture: true }));
        }
        Ok((what, title, Outcome::Read { etag, modified, is, indexed: keep, heard, points_to }))
    }

    fn read_list(&self, job: &Job, body: &[u8], kind: &str, etag: String, modified: String) -> Result<(&'static str, String, Outcome)> {
        let text = if body.starts_with(&[0x1f, 0x8b]) {
            use std::io::Read;
            let mut out = vec![];
            flate2::read::MultiGzDecoder::new(body).take(LIST as u64).read_to_end(&mut out).ok();
            decode(&out, "")
        } else {
            decode(body, kind)
        };
        let list = feeds::read(&text);
        let fresh = job.kind == Kind::Feed;
        let mut heard: Vec<Heard> = list.sitemaps.iter().take(50).filter_map(|s| address::tidy(&job.url.join(s).ok()?)).filter(|u| address::site(u) == job.site).map(|url| Heard { url, kind: Kind::Sitemap, wish: 0.9, text: String::new(), published: 0, furniture: true }).collect();
        for e in list.pages.into_iter().take(if fresh { 200 } else { 50_000 }) {
            let Some(url) = job.url.join(&e.url).ok().and_then(|u| address::tidy(&u)) else { continue };
            // A sitemap speaks for its own site only.
            if !fresh && address::site(&url) != job.site {
                continue;
            }
            let wish = if fresh { 0.95 } else { wish(&url, false) - 0.05 };
            heard.push(Heard { url, kind: Kind::Page, wish, text: e.title, published: if fresh { e.date.min(crate::now()) } else { 0 }, furniture: !fresh });
        }
        let n = heard.len();
        Ok(("list", format!("{n} pages"), Outcome::Read { etag, modified, is: text::hash(&text), indexed: true, heard, points_to: vec![] }))
    }
}

/// “Are you a robot?” Yes, and this is not what we came for.
fn is_a_door(title: &str, words: usize) -> bool {
    const DOORS: &[&str] = &["client challenge", "just a moment", "attention required", "access denied", "are you a robot", "verify you are human", "security check", "robot check", "pardon our interruption", "please wait", "checking your browser", "403 forbidden", "404 not found", "page not found", "not found", "error", "redirecting", "loading"];
    let title = title.trim().trim_end_matches(['.', '…', '!', '?']).to_lowercase();
    words < 150 && DOORS.iter().any(|d| title == *d || d.len() > 11 && title.starts_with(d))
}

/// How much we want to see a page before we have seen it, judged by its address.
fn wish(url: &Url, furniture: bool) -> f32 {
    if url.path() == "/" && url.query().is_none() {
        return 0.88;
    }
    let depth = url.path_segments().map_or(0, |s| s.filter(|s| !s.is_empty()).count()) as f32;
    let mut w = 0.74 - 0.06 * depth.min(7.0);
    if url.query().is_some() {
        w -= 0.12;
    }
    if furniture {
        w -= 0.06;
    }
    // Page 37 of a list of everything.
    let path = url.path();
    if ["/tag/", "/tags/", "/category/", "/page/", "/author/", "/archive/", "/user/"].iter().any(|p| path.contains(p)) {
        w -= 0.2;
    }
    w.max(0.03)
}

fn read_plain(text: &str, url: &Url) -> page::Found {
    let mut blocks: Vec<Block> = text.split("\n\n").map(|b| Block { heading: false, text: b.split_whitespace().collect::<Vec<_>>().join(" ") }).filter(|b| !b.text.is_empty()).take(2000).collect();
    let title = blocks.first().map(|b| b.text.chars().take(90).collect()).unwrap_or_default();
    if blocks.first().is_some_and(|b| b.text.chars().count() < 90) {
        blocks.remove(0);
    }
    page::Found { page: Page { url: url.to_string(), title, blocks, ..Default::default() }, ..Default::default() }
}

/// What people type when they mean an address.
pub fn parse(text: &str) -> Option<Url> {
    let text = text.trim();
    let whole = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
    address::tidy(&Url::parse(&whole).ok()?)
}
