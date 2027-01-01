//! What the site asks for, and anybody else who would like to.

use crate::config::Config;
use crate::crawl::{self, Crawler};
use crate::pictures::Pictures;
use crate::search::{self, Ask, Kind, Knobs, Search};
use axum::extract::{ConnectInfo, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};

pub struct App {
    pub config: Config,
    pub search: Arc<Search>,
    pub crawler: Arc<Crawler>,
    pub pictures: Pictures,
    pub started: i64,
    /// Searching takes the processor, and there are only so many of those.
    searching: Semaphore,
    /// How much each address may still ask for. Only in memory, and forgotten after a minute.
    visitors: Mutex<HashMap<IpAddr, (f32, Instant)>>,
}

type Shared = State<Arc<App>>;

impl App {
    pub fn new(config: Config, search: Arc<Search>, crawler: Arc<Crawler>, pictures: Pictures) -> Arc<Self> {
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        Arc::new(Self { config, search, crawler, pictures, started: crate::now(), searching: Semaphore::new(cores * 2), visitors: Default::default() })
    }

    /// Whether this address may ask for something that costs this much.
    fn may(&self, who: IpAddr, cost: f32) -> bool {
        let most = self.config.per_minute as f32;
        if most == 0.0 {
            return true;
        }
        let mut all = self.visitors.lock();
        let now = Instant::now();
        if all.len() > 10_000 {
            all.retain(|_, v| now.duration_since(v.1).as_secs() < 60);
        }
        let (left, since) = all.entry(who).or_insert((most, now));
        *left = (*left + now.duration_since(*since).as_secs_f32() * most / 60.0).min(most);
        *since = now;
        if *left < cost {
            return false;
        }
        *left -= cost;
        true
    }
}

pub fn routes(app: Arc<App>) -> Router {
    let admin = Router::new().route("/begin", post(begin)).route("/block", post(block)).route("/again", post(again)).route("/pause", post(pause)).route("/check", post(|| async { Json(json!({ "ok": true })) })).layer(from_fn_with_state(app.clone(), only_admin));
    let api = Router::new()
        .route("/search", get(search))
        .route("/suggest", get(suggest))
        .route("/page/{key}", get(page))
        .route("/site/{site}", get(site))
        .route("/somewhere", get(somewhere))
        .route("/stats", get(stats))
        .route("/live", get(live))
        .route("/health", get(|| async { "ok" }))
        .nest("/admin", admin)
        .fallback(|| async { (StatusCode::NOT_FOUND, Json(json!({ "error": "There is nothing here." }))) });
    let index = app.config.web.join("index.html");
    let site = ServeDir::new(&app.config.web).precompressed_br().precompressed_gzip().fallback(ServeFile::new(index));
    Router::new()
        .nest("/api", api)
        .route("/pic/{key}/{n}", get(picture))
        .route("/opensearch.xml", get(opensearch))
        .route("/robots.txt", get(|| async { "User-agent: *\nDisallow: /search\nDisallow: /api\nDisallow: /pic\nDisallow: /read\nDisallow: /lite\n" }))
        .route("/lite", get(lite))
        // What the site is made of is there or it is not. Everything else is a page, and the site knows which.
        .nest_service("/assets", ServeDir::new(app.config.web.join("assets")).precompressed_br().precompressed_gzip())
        .fallback_service(site)
        .layer(from_fn_with_state(app.clone(), at_the_door))
        .layer(CompressionLayer::new())
        .with_state(app)
}

/// Who is asking. Caddy says so in a header; we believe it only from our own machine.
fn who(peer: IpAddr, headers: &HeaderMap) -> IpAddr {
    if !crawl::address::is_private(peer) {
        return peer;
    }
    headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()).and_then(|v| v.rsplit(',').next()).and_then(|v| v.trim().parse().ok()).unwrap_or(peer)
}

async fn at_the_door(State(app): Shared, ConnectInfo(peer): ConnectInfo<SocketAddr>, request: Request, next: Next) -> Response {
    let path = request.uri().path().to_string();
    let cost = match path.as_str() {
        "/api/search" | "/lite" => 1.0,
        "/api/suggest" => 0.2,
        p if p.starts_with("/api/admin") => 4.0,
        p if p.starts_with("/api/site") => 2.0,
        p if p.starts_with("/pic/") => 0.1,
        p if p.starts_with("/api/") && p != "/api/health" => 0.5,
        _ => 0.0,
    };
    if cost > 0.0 && !app.may(who(peer.ip(), request.headers()), cost) {
        return (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "10")], Json(json!({ "error": "That was a lot at once. Take a breath, then try again." }))).into_response();
    }
    let mut answer = next.run(request).await;
    let h = answer.headers_mut();
    let mut set = |name: &'static str, value: &'static str| {
        h.entry(name).or_insert(HeaderValue::from_static(value));
    };
    set("content-security-policy", "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'");
    // Nobody you go to learns what you were looking for.
    set("referrer-policy", "no-referrer");
    set("x-content-type-options", "nosniff");
    set("permissions-policy", "camera=(), microphone=(), geolocation=(), interest-cohort=()");
    set("cross-origin-opener-policy", "same-origin");
    set("cache-control", if path.starts_with("/assets/") { "public, max-age=31536000, immutable" } else if path.starts_with("/api/") { "no-store" } else { "no-cache" });
    answer
}

async fn only_admin(State(app): Shared, request: Request, next: Next) -> Response {
    let key = app.config.admin_key.as_bytes();
    let given = request.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or("");
    if key.is_empty() {
        return oops(StatusCode::FORBIDDEN, "No ADMIN_KEY is set, so nobody can change anything from here.");
    }
    if !bool::from(given.as_bytes().ct_eq(key)) {
        return oops(StatusCode::UNAUTHORIZED, "That is not the key.");
    }
    next.run(request).await
}

fn oops(status: StatusCode, text: &str) -> Response {
    (status, Json(json!({ "error": text }))).into_response()
}

/// Runs something that takes the processor for a while.
async fn work<T: Send + 'static>(app: &Arc<App>, f: impl FnOnce(&App) -> T + Send + 'static) -> Result<T, Response> {
    let _slot = app.searching.acquire().await.map_err(|_| oops(StatusCode::SERVICE_UNAVAILABLE, "We are closing."))?;
    let app = app.clone();
    tokio::task::spawn_blocking(move || f(&app)).await.map_err(|_| oops(StatusCode::INTERNAL_SERVER_ERROR, "Something broke. It was not you."))
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
struct Asked {
    q: String,
    kind: String,
    page: usize,
    fresh: f32,
    famous: f32,
    exact: f32,
    safe: String,
    langs: String,
    more: String,
    less: String,
    never: String,
    literal: String,
    n: usize,
}

fn list(text: &str) -> Vec<String> {
    text.split(',').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).take(200).collect()
}

impl Asked {
    fn ask(self, headers: &HeaderMap) -> Ask {
        let mut langs: Vec<String> = list(&self.langs);
        if langs.is_empty() {
            let said = headers.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).unwrap_or("");
            langs = said.split(',').filter_map(|l| l.trim().get(..2)).map(str::to_lowercase).collect();
            langs.dedup();
        }
        langs.truncate(6);
        let knob = |k: f32| if k.is_finite() { (k.clamp(-1.0, 1.0) * 20.0).round() / 20.0 } else { 0.0 };
        Ask {
            text: self.q.chars().take(400).collect(),
            kind: match self.kind.as_str() {
                "pictures" => Kind::Pictures,
                "fresh" => Kind::Fresh,
                _ => Kind::Web,
            },
            page: self.page.min(30),
            per_page: if self.n == 0 { 10 } else { self.n.clamp(1, 50) },
            knobs: Knobs { age: knob(self.fresh), fame: knob(self.famous), exact: knob(self.exact) },
            langs,
            safe: self.safe != "0",
            more: list(&self.more),
            less: list(&self.less),
            never: list(&self.never),
            literal: self.literal == "1",
        }
    }
}

async fn search(State(app): Shared, headers: HeaderMap, Query(asked): Query<Asked>) -> Response {
    let ask = asked.ask(&headers);
    match work(&app, move |app| app.search.ask(&ask)).await {
        Ok(answer) => Json(&*answer).into_response(),
        Err(e) => e,
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Typed {
    q: String,
    /// `opensearch`, for the address bar of a browser.
    format: String,
}

async fn suggest(State(app): Shared, Query(t): Query<Typed>) -> Response {
    let q = t.q.clone();
    let all = match work(&app, move |app| app.search.suggest(&q, 7)).await {
        Ok(all) => all,
        Err(e) => return e,
    };
    if t.format == "opensearch" {
        let all: Vec<_> = all.into_iter().map(|s| s.text).collect();
        return ([(header::CONTENT_TYPE, "application/x-suggestions+json")], serde_json::to_string(&json!([t.q, all])).unwrap_or_default()).into_response();
    }
    Json(all).into_response()
}

/// A page to read here, without everything around it.
async fn page(State(app): Shared, Path(key): Path<String>) -> Response {
    let Some(key) = search::read_key(&key) else { return oops(StatusCode::NOT_FOUND, "There is no such page.") };
    match work(&app, move |app| app.search.page(key)).await {
        Err(e) => e,
        Ok(None) => oops(StatusCode::NOT_FOUND, "That page is not here any more."),
        Ok(Some((p, f, weight))) => {
            let pictures: Vec<_> = p.pictures.iter().enumerate().map(|(n, p)| search::picture_of(key, n, p)).collect();
            Json(json!({
                "key": search::show_key(key), "url": p.url, "site": search::site_of(&p.url), "siteName": p.site_name, "title": search::title_of(&p),
                "description": if p.no_lines { "" } else { &p.description },
                "blocks": if p.no_copy { vec![] } else { p.blocks }, "noCopy": p.no_copy, "pictures": pictures, "trackers": p.trackers,
                "published": f.published, "fetched": f.fetched, "words": f.words, "fame": weight as u32 * 100 / 255,
                "lang": crate::index::segment::lang_name(f.lang),
            }))
            .into_response()
        }
    }
}

async fn somewhere(State(app): Shared, Query(asked): Query<Asked>) -> Response {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    match work(&app, move |app| app.search.somewhere(seed, asked.safe != "0")).await {
        Err(e) => e,
        Ok(None) => oops(StatusCode::NOT_FOUND, "There is nowhere to go yet."),
        Ok(Some((p, f))) => Json(json!({ "key": search::show_key(f.key), "url": p.url, "site": search::site_of(&p.url), "title": search::title_of(&p), "description": p.description, "picture": p.pictures.first().map(|x| search::picture_of(f.key, 0, x)) })).into_response(),
    }
}

async fn site(State(app): Shared, Path(name): Path<String>) -> Response {
    let found = work(&app, move |app| -> anyhow::Result<Option<serde_json::Value>> {
        let name = name.trim_start_matches("www.").to_lowercase();
        let about = app.crawler.store.about(&name)?;
        let mut all = app.search.index.of_site(&name);
        if about.is_none() && all.is_empty() {
            return Ok(None);
        }
        let one = |(s, d, f, w): &(Arc<crate::index::segment::Segment>, u32, crate::index::segment::Facts, u8)| {
            let p = s.stored(*d).ok()?;
            Some(json!({ "key": search::show_key(f.key), "url": p.url, "title": search::title_of(&p), "published": f.published, "fetched": f.fetched, "fame": *w as u32 * 100 / 255,
                "picture": p.pictures.first().map(|x| search::picture_of(f.key, 0, x)) }))
        };
        all.sort_by_key(|p| std::cmp::Reverse((p.2.flags & crate::index::segment::HOME != 0, p.3, p.2.quality)));
        let home = all.first().and_then(|(s, d, ..)| s.stored(*d).ok());
        let top: Vec<_> = all.iter().take(9).filter_map(one).collect();
        let keys: Vec<u64> = all.iter().take(60).map(|p| p.2.key).collect();
        let trackers: Vec<u8> = all.iter().take(20).filter_map(|(s, d, ..)| Some(s.stored(*d).ok()?.trackers)).collect();
        let fame = all.iter().map(|p| p.3).max().unwrap_or(0) as u32 * 100 / 255;
        let mut langs: HashMap<&str, u32> = HashMap::new();
        all.iter().for_each(|p| *langs.entry(crate::index::segment::lang_name(p.2.lang)).or_default() += 1);
        let mut langs: Vec<_> = langs.into_iter().filter(|l| !l.0.is_empty()).collect();
        langs.sort_by_key(|l| std::cmp::Reverse(l.1));
        let words: u64 = all.iter().map(|p| p.2.words as u64).sum();
        let pages = all.len();
        all.retain(|p| p.2.published > 0);
        all.sort_by_key(|p| std::cmp::Reverse(p.2.published));
        let new: Vec<_> = all.iter().take(6).filter_map(one).collect();
        let bot = app.config.bot();
        let robots = about.as_ref().map(|a| crawl::robots::Robots::parse(&a.robots, &bot));
        Ok(Some(json!({
            "site": name, "title": home.as_ref().map(|h| h.title.clone()), "description": home.as_ref().map(|h| h.description.clone()),
            "pages": pages, "words": words, "fame": fame, "langs": langs.iter().take(3).map(|l| l.0).collect::<Vec<_>>(),
            "trackers": trackers.iter().map(|t| *t as f32).sum::<f32>() / trackers.len().max(1) as f32,
            "top": top, "new": new, "friends": app.crawler.store.pointing_to(&keys, &name, 12)?,
            "crawl": about, "closed": robots.is_some_and(|r| !r.allows("/")),
        })))
    })
    .await;
    match found {
        Err(e) => e,
        Ok(Ok(Some(all))) => Json(all).into_response(),
        Ok(Ok(None)) => oops(StatusCode::NOT_FOUND, "We have never been there."),
        Ok(Err(e)) => {
            eprintln!("site: {e:#}");
            oops(StatusCode::INTERNAL_SERVER_ERROR, "Something broke. It was not you.")
        }
    }
}

async fn stats(State(app): Shared) -> Response {
    let c = &app.crawler;
    let vocab = app.search.learner.get();
    Json(json!({
        "pages": app.search.index.len(), "sites": c.store.sites(), "heard": c.store.heard_of(), "words": vocab.word_count(), "bytes": app.search.index.bytes(),
        "most": app.config.max_pages, "crawling": app.config.crawl && !c.paused.load(Relaxed), "on": app.config.crawl, "outNow": c.out_now.load(Relaxed), "workers": app.config.workers,
        "fetched": c.fetched.load(Relaxed), "traffic": c.bytes.load(Relaxed), "minutes": c.minutes(), "since": app.started, "admin": !app.config.admin_key.is_empty(),
        "agent": app.config.agent, "bot": app.config.bot(), "delay": app.config.delay, "version": env!("CARGO_PKG_VERSION"),
        "biggest": vocab.sites().iter().take(30).collect::<Vec<_>>(),
    }))
    .into_response()
}

async fn live(State(app): Shared) -> impl IntoResponse {
    let before: Vec<_> = app.crawler.latest.lock().iter().cloned().collect();
    let now = tokio_stream::wrappers::BroadcastStream::new(app.crawler.events.subscribe()).filter_map(|e| async { e.ok() });
    let all = futures_util::stream::iter(before).chain(now).map(|e| Event::default().json_data(e));
    Sse::new(all).keep_alive(KeepAlive::default())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Width {
    w: u32,
}

/// A small copy of a picture that is on a page we know. Anything else would make us a door for everybody.
async fn picture(State(app): Shared, Path((key, n)): Path<(String, usize)>, Query(width): Query<Width>) -> Response {
    let none = || (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "public, max-age=3600")]).into_response();
    let Some(key) = search::read_key(&key) else { return none() };
    let url = app.search.page(key).and_then(|(p, ..)| p.pictures.get(n).map(|p| p.url.clone()));
    let Some(url) = url else { return none() };
    // A place to avoid is avoided for its pictures too.
    if url::Url::parse(&url).is_ok_and(|u| app.crawler.store.unwanted(&crawl::address::site(&u))) {
        return none();
    }
    match app.pictures.get(&url, width.w).await {
        Ok((b, kind)) => ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "public, max-age=604800")], b).into_response(),
        Err(_) => none(),
    }
}

fn base(headers: &HeaderMap) -> String {
    let get = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
    let host = get("x-forwarded-host").or(get("host")).unwrap_or("localhost").replace(['"', '<', '>', '&', '\''], "");
    let scheme = if get("x-forwarded-proto") == Some("https") { "https" } else { "http" };
    format!("{scheme}://{host}")
}

/// So that a browser can use this from its address bar.
async fn opensearch(headers: HeaderMap) -> Response {
    let base = base(&headers);
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/">
  <ShortName>m5r-search</ShortName>
  <Description>A search engine with its own eyes.</Description>
  <InputEncoding>UTF-8</InputEncoding>
  <Image width="64" height="64" type="image/svg+xml">{base}/icon.svg</Image>
  <Url type="text/html" template="{base}/search?q={{searchTerms}}"/>
  <Url type="application/x-suggestions+json" template="{base}/api/suggest?format=opensearch&amp;q={{searchTerms}}"/>
</OpenSearchDescription>
"#
    );
    ([(header::CONTENT_TYPE, "application/opensearchdescription+xml")], xml).into_response()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The same results without a script, a picture or a font. For text browsers, very old phones, and bad trains.
async fn lite(State(app): Shared, headers: HeaderMap, Query(asked): Query<Asked>) -> Response {
    let ask = asked.ask(&headers);
    let q = escape(&ask.text);
    let n = ask.page;
    let mut out = format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width'><title>{}</title><style>body{{font:17px/1.45 system-ui,sans-serif;max-width:40rem;margin:2rem auto;padding:0 1rem}}input{{font:inherit;padding:.5rem .8rem;border:2px solid;border-radius:1rem;width:70%}}article{{margin:1.6rem 0}}h2{{font-size:1.15rem;margin:0}}p{{margin:.2rem 0}}small{{opacity:.7}}</style><form action=/lite><input name=q value=\"{q}\" autofocus aria-label=Search> <button>Find</button></form>",
        if q.is_empty() { "m5r-search".into() } else { q.clone() }
    );
    if !ask.text.trim().is_empty() {
        let answer = match work(&app, move |app| app.search.ask(&ask)).await {
            Ok(a) => a,
            Err(e) => return e,
        };
        let pieces = |all: &[search::snippet::Piece]| all.iter().map(|p| if p.hit { format!("<b>{}</b>", escape(&p.text)) } else { escape(&p.text) }).collect::<String>();
        out.push_str(&format!("<p><small>{} pages</small></p>", answer.total));
        if let Some(i) = &answer.instead {
            out.push_str(&format!("<p>This is for <b>{}</b>.</p>", escape(i)));
        }
        for h in &answer.hits {
            out.push_str(&format!("<article><h2><a rel=noreferrer href=\"{}\">{}</a></h2><small>{}</small><p>{}</p></article>", escape(&h.url), pieces(&h.title), escape(&h.site), pieces(&h.text)));
        }
        if answer.hits.is_empty() {
            out.push_str("<p>Nothing. Try fewer words.</p>");
        }
        if answer.more {
            out.push_str(&format!("<form action=/lite><input type=hidden name=q value=\"{q}\"><button name=page value={}>More</button></form>", n + 1));
        }
    }
    Html(out).into_response()
}

#[derive(Deserialize)]
struct Urls {
    urls: Vec<String>,
}
#[derive(Deserialize)]
struct Site {
    site: String,
}
#[derive(Deserialize)]
struct Key {
    key: String,
}
#[derive(Deserialize)]
struct Paused {
    paused: bool,
}

fn done(result: Result<anyhow::Result<serde_json::Value>, Response>) -> Response {
    match result {
        Ok(Ok(v)) => Json(v).into_response(),
        Ok(Err(e)) => {
            eprintln!("admin: {e:#}");
            oops(StatusCode::INTERNAL_SERVER_ERROR, "That did not work. The log knows more.")
        }
        Err(e) => e,
    }
}

async fn begin(State(app): Shared, Json(b): Json<Urls>) -> Response {
    let urls: Vec<_> = b.urls.iter().filter_map(|u| crawl::parse(u)).filter(|u| app.config.allow_private || !crawl::address::is_private_url(u)).take(500).collect();
    if urls.is_empty() {
        return oops(StatusCode::BAD_REQUEST, "That is not an address on the web.");
    }
    done(work(&app, move |app| Ok(json!({ "new": app.crawler.store.begin(&urls)? }))).await)
}
async fn block(State(app): Shared, Json(b): Json<Site>) -> Response {
    done(
        work(&app, move |app| {
            let keys = app.crawler.store.block(b.site.trim().trim_start_matches("www."))?;
            let n = keys.len();
            app.search.index.remove(keys);
            Ok(json!({ "gone": n }))
        })
        .await,
    )
}
async fn again(State(app): Shared, Json(b): Json<Key>) -> Response {
    let Some(key) = search::read_key(&b.key) else { return oops(StatusCode::BAD_REQUEST, "There is no such page.") };
    done(work(&app, move |app| Ok(json!({ "ok": app.crawler.store.again(key)? }))).await)
}
async fn pause(State(app): Shared, Json(b): Json<Paused>) -> Response {
    done(work(&app, move |app| app.crawler.pause(b.paused).map(|_| json!({ "paused": b.paused }))).await)
}
