//! A page as we know it: what is on it, without the menus, the footers and the rest of the furniture.

use crate::{crawl::address, text};
use scraper::node::Element;
use scraper::{ElementRef, Html, Node, Selector};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::LazyLock;
use url::Url;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Block {
    pub heading: bool,
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Picture {
    pub url: String,
    pub alt: String,
    /// 0 when the page does not say.
    pub wide: u32,
    pub high: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub key: u64,
    pub url: String,
    pub site: String,
    pub title: String,
    pub site_name: String,
    pub description: String,
    pub blocks: Vec<Block>,
    pub pictures: Vec<Picture>,
    /// What other pages call it when they point here.
    pub called: Vec<String>,
    pub lang: String,
    pub published: i64,
    pub fetched: i64,
    pub fingerprint: u64,
    pub quality: u8,
    pub trackers: u8,
    pub home: bool,
    pub adult: bool,
    pub depth: u8,
    /// Not to be shown here in full.
    pub no_copy: bool,
    /// Not even two lines of it.
    pub no_lines: bool,
}

/// What is kept of it to show later.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stored {
    pub url: String,
    pub title: String,
    pub site_name: String,
    pub description: String,
    pub blocks: Vec<Block>,
    pub pictures: Vec<Picture>,
    pub trackers: u8,
    pub no_copy: bool,
    pub no_lines: bool,
}

/// So many bytes of text from one page: some forty thousand words.
const MOST_TEXT: usize = 250_000;

impl Page {
    pub fn stored(&self) -> Stored {
        Stored {
            url: self.url.clone(),
            title: self.title.clone(),
            site_name: self.site_name.clone(),
            description: self.description.clone(),
            blocks: self.blocks.clone(),
            pictures: self.pictures.clone(),
            trackers: self.trackers,
            no_copy: self.no_copy,
            no_lines: self.no_lines,
        }
    }

    /// Fills in what follows from the rest.
    pub fn settle(mut self) -> Self {
        if let Ok(url) = Url::parse(&self.url) {
            self.key = address::key(&url);
            self.site = address::site(&url);
            self.home = is_a_front_page(&url);
            self.depth = url.path_segments().map_or(0, |s| s.filter(|s| !s.is_empty()).count().min(20) as u8);
        }
        // The rest of a book is found by its beginning.
        let mut room = MOST_TEXT;
        self.blocks.retain_mut(|b| {
            if b.text.len() > room {
                let cut = b.text.floor_char_boundary(room);
                b.text.truncate(b.text[..cut].rfind(' ').unwrap_or(cut));
            }
            room -= b.text.len().min(room);
            !b.text.is_empty()
        });
        let all: String = self.blocks.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join("\n");
        let words: Vec<&str> = all.split_whitespace().take(5000).collect();
        self.fingerprint = if words.len() < 20 { text::hash(&self.url) } else { text::fingerprint(&words) };
        if self.lang.is_empty()
            && let Some(l) = whatlang::detect(&format!("{} {}", self.title, all.chars().take(3000).collect::<String>())).filter(|l| l.is_reliable())
        {
            self.lang = two_letters(l.lang().code()).into();
        }
        self.adult = self.adult || sounds_adult(&self.title, &self.description, &words);
        self.quality = quality(&self, words.len());
        self
    }
}

/// `/`, and `/en` or `/pt-BR` of a site that speaks more than one language.
fn is_a_front_page(url: &Url) -> bool {
    let path = url.path().trim_matches('/');
    let (lang, land) = path.split_once(['-', '_']).unwrap_or((path, "xx"));
    let two = |t: &str| t.len() == 2 && t.chars().all(|c| c.is_ascii_alphabetic());
    url.query().is_none() && (path.is_empty() || two(lang) && two(land) && lang.chars().all(|c| c.is_ascii_lowercase()))
}

/// What a page says besides its words: where it points to, and what it wants us to do.
#[derive(Default, Debug)]
pub struct Found {
    pub page: Page,
    pub links: Vec<Link>,
    pub feeds: Vec<Url>,
    pub canonical: Option<Url>,
    pub no_index: bool,
    pub no_follow: bool,
    pub refresh: Option<Url>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub to: Url,
    pub text: String,
    /// In the menu or the footer, where it says little about the page.
    pub furniture: bool,
}

macro_rules! select {
    ($css:literal) => {{
        static S: LazyLock<Selector> = LazyLock::new(|| Selector::parse($css).expect("a selector that is right"));
        &*S
    }};
}

fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn short(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        None => text.into(),
        Some((i, _)) => {
            let cut = text[..i].rfind(' ').filter(|c| *c > i / 2).unwrap_or(i);
            format!("{}…", text[..cut].trim_end_matches([',', '.', ' ', ':', ';']))
        }
    }
}

const SKIP: &[&str] = &["script", "style", "noscript", "template", "svg", "math", "iframe", "object", "button", "select", "input", "textarea", "canvas", "dialog", "head"];
const FURNITURE: &[&str] = &["nav", "footer", "aside", "menu", "form"];

fn has_word(value: &str, words: &[&str]) -> bool {
    value.split(|c: char| !c.is_ascii_alphanumeric()).any(|part| words.iter().any(|w| part.eq_ignore_ascii_case(w)))
}

/// Menus, footers, cookie notes, share buttons: there on every page of a site, and about none of them.
fn is_furniture(e: &Element, inside_article: bool) -> bool {
    let name = e.name();
    if FURNITURE.contains(&name) || name == "header" && !inside_article {
        return true;
    }
    if matches!(e.attr("role"), Some("navigation" | "banner" | "contentinfo" | "complementary" | "search" | "dialog" | "menu" | "menubar")) {
        return true;
    }
    if matches!(name, "body" | "html" | "main" | "article") {
        return false;
    }
    let words = ["nav", "navbar", "navigation", "footer", "sidebar", "breadcrumb", "breadcrumbs", "cookie", "cookies", "consent", "newsletter", "subscribe", "share", "social", "related", "promo", "advert", "ads", "banner", "popup", "modal", "pagination", "toc", "navbox", "catlinks", "editsection", "skip", "hatnote", "noprint", "jump"];
    e.attr("class").is_some_and(|c| c.len() < 200 && has_word(c, &words)) || e.id().is_some_and(|c| has_word(c, &words))
}
fn is_hidden(e: &Element) -> bool {
    e.attr("hidden").is_some() || e.attr("aria-hidden") == Some("true") || e.attr("style").is_some_and(|s| s.replace(' ', "").contains("display:none"))
}

const BLOCKS: &[&str] = &["p", "div", "section", "article", "main", "li", "ul", "ol", "dl", "dt", "dd", "table", "tr", "blockquote", "pre", "figure", "figcaption", "h1", "h2", "h3", "h4", "h5", "h6", "details", "summary", "hr", "header", "address", "body", "caption", "thead", "tbody"];

/// Puts the page together while walking down the tree.
struct Reader<'a> {
    base: &'a Url,
    blocks: Vec<Block>,
    /// The paragraph being read, and how much of it is links.
    now: String,
    in_links: usize,
    heading: bool,
    links: Vec<Link>,
    pictures: Vec<Picture>,
}

impl Reader<'_> {
    fn close(&mut self) {
        let text = clean(&self.now);
        let long = text.chars().count();
        // A paragraph that is all links is a menu somebody forgot to call one.
        let menu = !self.heading && long > 0 && self.in_links * 10 > self.now.len() * 8 && long < 200;
        if long > 1 && !menu && !(self.blocks.last().is_some_and(|b| b.text == text)) {
            self.blocks.push(Block { heading: self.heading, text });
        }
        self.now.clear();
        self.in_links = 0;
    }

    fn walk(&mut self, node: ElementRef, furniture: bool, in_article: bool, in_link: bool, depth: u32) {
        if depth > 250 {
            return;
        }
        for child in node.children() {
            match child.value() {
                Node::Text(t) if !furniture => {
                    self.now.push_str(t);
                    if in_link {
                        self.in_links += t.len();
                    }
                }
                Node::Element(e) => {
                    let name = e.name();
                    if SKIP.contains(&name) || is_hidden(e) {
                        continue;
                    }
                    let Some(el) = ElementRef::wrap(child) else { continue };
                    let in_article = in_article || matches!(name, "article" | "main");
                    let furniture = furniture || is_furniture(e, in_article);
                    if name == "a" {
                        self.link(el, e, furniture);
                    }
                    if name == "img" && !furniture {
                        self.picture(el, e);
                    }
                    let block = BLOCKS.contains(&name);
                    if block && !furniture {
                        self.close();
                        self.heading = matches!(name, "h1" | "h2" | "h3" | "h4");
                    }
                    self.walk(el, furniture, in_article, in_link || name == "a", depth + 1);
                    if block && !furniture {
                        self.close();
                        self.heading = false;
                    } else if matches!(name, "br" | "td" | "th") {
                        self.now.push(' ');
                    }
                }
                _ => {}
            }
        }
    }

    fn link(&mut self, el: ElementRef, e: &Element, furniture: bool) {
        let Some(href) = e.attr("href") else { return };
        if e.attr("rel").is_some_and(|r| has_word(r, &["nofollow", "ugc", "sponsored"])) || self.links.len() > 2000 {
            return;
        }
        let Some(to) = self.base.join(href.trim()).ok().and_then(|u| address::tidy(&u)) else { return };
        let mut text = clean(&el.text().collect::<String>());
        if text.is_empty() {
            text = el.select(select!("img[alt]")).next().and_then(|i| i.attr("alt")).map(clean).unwrap_or_default();
        }
        self.links.push(Link { to, text: short(&text, 120), furniture });
    }

    fn picture(&mut self, el: ElementRef, e: &Element) {
        let src = ["data-src", "data-original", "src"].iter().find_map(|a| e.attr(a)).filter(|s| !s.starts_with("data:"));
        let Some(url) = src.and_then(|s| self.base.join(s.trim()).ok()).filter(|u| matches!(u.scheme(), "http" | "https")) else { return };
        let size = |a| e.attr(a).and_then(|v| v.trim_end_matches("px").parse::<u32>().ok()).unwrap_or(0);
        let (wide, high) = (size("width"), size("height"));
        // Icons, lines and counters.
        if (wide > 0 && wide < 140) || (high > 0 && high < 100) || url.path().ends_with(".svg") || url.as_str().len() > 1000 {
            return;
        }
        let mut alt = clean(e.attr("alt").unwrap_or(""));
        let figure = el.ancestors().take(5).filter_map(ElementRef::wrap).find(|a| a.value().name() == "figure");
        if let Some(caption) = figure.and_then(|f| f.select(select!("figcaption")).next()) {
            let caption = clean(&caption.text().collect::<String>());
            if !caption.is_empty() && !alt.contains(&caption) {
                alt = if alt.is_empty() || caption.contains(&alt) { caption } else { format!("{alt}. {caption}") };
            }
        }
        if alt.chars().count() < 3 || self.pictures.iter().any(|p| p.url == url.as_str()) || self.pictures.len() >= 24 {
            return;
        }
        self.pictures.push(Picture { url: url.into(), alt: short(&alt, 240), wide, high });
    }
}

const TRACKERS: &[&str] = &["googletagmanager.com", "google-analytics.com", "doubleclick.net", "googlesyndication.com", "googleadservices.com", "connect.facebook.net", "facebook.com/tr", "hotjar.com", "segment.com", "segment.io", "mixpanel.com", "amplitude.com", "fullstory.com", "clarity.ms", "criteo", "taboola.com", "outbrain.com", "quantserve.com", "scorecardresearch.com", "chartbeat.com", "adnxs.com", "amazon-adsystem.com", "munchkin.marketo", "hs-scripts.com", "hs-analytics.net", "snap.licdn.com", "ads-twitter.com", "analytics.tiktok.com", "optimizely.com", "newrelic.com", "nr-data.net", "bat.bing.com", "mc.yandex", "onesignal.com", "intercom.io", "drift.com", "pubmatic.com", "rubiconproject.com"];

/// Reads a page. `url` is where it was found, after all redirects.
pub fn read(html: &str, url: &Url) -> Found {
    let doc = Html::parse_document(html);
    let mut found = Found::default();
    let base = doc.select(select!("base[href]")).next().and_then(|b| url.join(b.attr("href")?).ok()).unwrap_or_else(|| url.clone());
    let meta = |names: &[&str]| -> Option<String> {
        names.iter().find_map(|name| {
            doc.select(select!("meta[content]"))
                .find(|m| ["name", "property", "itemprop", "http-equiv"].iter().any(|a| m.attr(a).is_some_and(|v| v.eq_ignore_ascii_case(name))))
                .and_then(|m| m.attr("content"))
                .map(clean)
                .filter(|c| !c.is_empty())
        })
    };
    for m in doc.select(select!("meta[name][content]")) {
        if matches!(m.attr("name").unwrap_or("").to_ascii_lowercase().as_str(), "robots" | "m5r-search") {
            found.asked(&robots_says(m.attr("content").unwrap_or("")));
        }
    }
    for l in doc.select(select!("link[rel][href]")) {
        let (rel, href) = (l.attr("rel").unwrap_or(""), l.attr("href").unwrap_or(""));
        if has_word(rel, &["canonical"]) {
            found.canonical = found.canonical.or_else(|| base.join(href).ok().and_then(|u| address::tidy(&u)));
        } else if has_word(rel, &["alternate"]) && l.attr("type").is_some_and(|t| t.contains("rss") || t.contains("atom")) && found.feeds.len() < 4 {
            found.feeds.extend(base.join(href).ok().and_then(|u| address::tidy(&u)));
        }
    }
    found.refresh = meta(&["refresh"]).and_then(|r| {
        let (wait, to) = r.split_once(';')?;
        let to = to.trim().get(4..).filter(|_| to.trim().to_ascii_lowercase().starts_with("url="))?;
        (wait.trim().parse::<f32>().ok()? < 6.0).then(|| base.join(to.trim_matches(['"', '\''])).ok().and_then(|u| address::tidy(&u)))?
    });

    let mut reader = Reader { base: &base, blocks: vec![], now: String::new(), in_links: 0, heading: false, links: vec![], pictures: vec![] };
    if let Some(body) = doc.select(select!("body")).next() {
        reader.walk(body, false, false, false, 0);
        reader.close();
    }
    let page = &mut found.page;
    let title = doc.select(select!("head > title")).next().map(|t| clean(&t.text().collect::<String>())).filter(|t| !t.is_empty());
    let first_heading = doc.select(select!("h1")).next().map(|t| clean(&t.text().collect::<String>())).filter(|t| t.chars().count() > 2);
    page.url = url.to_string();
    page.site_name = short(&meta(&["og:site_name", "application-name"]).unwrap_or_default(), 60);
    page.title = short(&title.or_else(|| meta(&["og:title", "twitter:title"])).or(first_heading).unwrap_or_default(), 200);
    page.description = short(&meta(&["description", "og:description", "twitter:description"]).unwrap_or_default(), 400);
    page.lang = doc.root_element().attr("lang").map(|l| l.get(..2).unwrap_or("").to_ascii_lowercase()).filter(|l| l.len() == 2).unwrap_or_default();
    page.published = date_of(&doc, &meta, url);
    page.blocks = reader.blocks;
    page.pictures = reader.pictures;
    if let Some(one) = meta(&["og:image", "twitter:image"]).and_then(|i| base.join(&i).ok()).filter(|u| !u.path().ends_with(".svg") && matches!(u.scheme(), "http" | "https") && u.as_str().len() < 1000) {
        let size = |n: &str| meta(&[n]).and_then(|v| v.parse().ok()).unwrap_or(0);
        let alt = meta(&["og:image:alt", "twitter:image:alt"]).unwrap_or_else(|| page.title.clone());
        page.pictures.retain(|p| p.url != one.as_str());
        page.pictures.insert(0, Picture { url: one.into(), alt: short(&alt, 240), wide: size("og:image:width"), high: size("og:image:height") });
    }
    let mut trackers: HashSet<&&str> = HashSet::new();
    for s in doc.select(select!("script, img[src], iframe[src]")) {
        let of = s.attr("src").map(str::to_string).unwrap_or_else(|| s.text().collect());
        trackers.extend(TRACKERS.iter().filter(|t| of.contains(**t)));
    }
    page.trackers = trackers.len().min(255) as u8;
    page.adult = meta(&["rating"]).is_some_and(|r| has_word(&r, &["adult", "mature", "restricted"]) || r.contains("RTA-5042"));
    let mut seen = HashSet::new();
    found.links = reader.links.into_iter().filter(|l| seen.insert((l.to.clone(), l.text.clone()))).collect();
    if found.no_follow {
        found.links.clear();
    }
    found
}

/// What a page asks of search engines.
#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub struct Asks {
    pub no_index: bool,
    pub no_follow: bool,
    pub no_copy: bool,
    pub no_lines: bool,
}

/// `noindex, nofollow` and its relatives, in a header or on the page.
pub fn robots_says(value: &str) -> Asks {
    let all: Vec<String> = value.split(',').map(|v| v.trim().to_ascii_lowercase()).collect();
    let has = |w: &str| all.iter().any(|v| v == w || v == "none");
    let only = |w: &str| all.iter().any(|v| v == w);
    Asks { no_index: has("noindex"), no_follow: has("nofollow"), no_copy: only("noarchive") || only("nocache"), no_lines: only("nosnippet") || only("max-snippet:0") }
}

impl Found {
    pub fn asked(&mut self, asks: &Asks) {
        self.no_index |= asks.no_index;
        self.no_follow |= asks.no_follow;
        self.page.no_copy |= asks.no_copy | asks.no_lines;
        self.page.no_lines |= asks.no_lines;
    }
}

/// When it was written, if it says so anywhere.
fn date_of(doc: &Html, meta: &impl Fn(&[&str]) -> Option<String>, url: &Url) -> i64 {
    let said = meta(&["article:published_time", "datePublished", "date", "dc.date", "dc.date.issued", "dcterms.created", "pubdate", "publish-date", "og:published_time", "article:modified_time"]).and_then(|d| date(&d));
    let in_data = || {
        doc.select(select!("script[type='application/ld+json']")).find_map(|s| {
            let text = s.text().collect::<String>();
            let at = text.find("\"datePublished\"")?;
            date(text[at + 15..].split('"').nth(1)?)
        })
    };
    let in_time = || doc.select(select!("article time[datetime], main time[datetime], time[pubdate], .post time[datetime], .entry-date")).find_map(|t| date(t.attr("datetime")?));
    let in_address = || {
        let parts: Vec<u32> = url.path_segments()?.take(6).flat_map(|p| p.split('-').take(3)).filter_map(|p| if p.len() <= 4 { p.parse().ok() } else { None }).collect();
        let at = parts.iter().position(|y| (1995..2100).contains(y))?;
        let (month, day) = (*parts.get(at + 1)?, parts.get(at + 2).copied().filter(|d| (1..=31).contains(d)).unwrap_or(1));
        chrono::NaiveDate::from_ymd_opt(parts[at] as i32, month, day)?.and_hms_opt(12, 0, 0).map(|d| d.and_utc().timestamp())
    };
    let when = said.or_else(in_data).or_else(in_time).or_else(in_address).unwrap_or(0);
    // Nothing on the web is older than the web, and nothing comes from tomorrow.
    if when > 650_000_000 && when < crate::now() + 86_400 { when } else { 0 }
}

pub fn date(text: &str) -> Option<i64> {
    use chrono::{DateTime, NaiveDate, NaiveDateTime};
    let text = text.trim();
    if let Ok(d) = DateTime::parse_from_rfc3339(text).or_else(|_| DateTime::parse_from_rfc2822(text)).or_else(|_| DateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%z")) {
        return Some(d.timestamp());
    }
    for f in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M"] {
        if let Ok(d) = NaiveDateTime::parse_from_str(text.trim_end_matches('Z'), f) {
            return Some(d.and_utc().timestamp());
        }
    }
    let day = text.get(..10).and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    let day = day.or_else(|| ["%B %d, %Y", "%b %d, %Y", "%d %B %Y", "%d %b %Y", "%Y/%m/%d"].iter().find_map(|f| NaiveDate::parse_from_str(text, f).ok()));
    Some(day?.and_hms_opt(12, 0, 0)?.and_utc().timestamp())
}

fn sounds_adult(title: &str, description: &str, words: &[&str]) -> bool {
    const PLAIN: &[&str] = &["porn", "porno", "pornography", "xxx", "hentai", "milf", "blowjob", "creampie", "nsfw", "camgirl", "camgirls", "gangbang", "cumshot", "onlyfans", "xvideos", "pornhub", "escorts"];
    let hit = |w: &str| PLAIN.iter().any(|p| w.trim_matches(|c: char| !c.is_alphanumeric()).eq_ignore_ascii_case(p));
    let on_top = title.split_whitespace().chain(description.split_whitespace()).filter(|w| hit(w)).count();
    let inside = words.iter().filter(|w| hit(w)).count();
    // An article about it mentions it. A page of it says nothing else.
    on_top >= 2 || (on_top >= 1 && inside * 60 > words.len().max(1)) || inside >= 6 && inside * 40 > words.len()
}

/// How much of a page is in sentences, from 0 to 1.
fn told(page: &Page) -> f32 {
    let (mut all, mut told) = (1, 0);
    for b in page.blocks.iter().take(3000) {
        let words: Vec<&str> = b.text.split_whitespace().take(3000).collect();
        // Languages that do not put spaces between words have marks of their own, and are left in peace.
        let wide = b.text.chars().take(200).any(|c| matches!(c, '。' | '、' | '，' | '।' | '።' | '។' | '\u{0e00}'..='\u{0e7f}'));
        let ends = words.iter().filter(|w| w.trim_end_matches(['"', '”', '’', ')', '\'']).ends_with(['.', '!', '?', ':', ';', ',', '؟', '،'])).count();
        all += words.len().max(1);
        if wide || words.len() > 5 && ends * 40 >= words.len() {
            told += words.len().max(1);
        }
    }
    (told as f32 / all as f32).min(1.0)
}

/// How much there is to read, and how little is in the way.
fn quality(page: &Page, words: usize) -> u8 {
    let long = (words as f32 / 400.0).min(1.0).sqrt();
    let mut q = 0.25 + 0.55 * long;
    if page.title.chars().count() >= 4 {
        q += 0.08;
    }
    // A long list of everything has every word in it and says nothing.
    q -= 0.5 * (1.0 - told(page) * 2.0).max(0.0) * (words as f32 / 1500.0).min(1.0);
    if page.title.starts_with("Index of /") {
        q -= 0.4;
    }
    if !page.description.is_empty() {
        q += 0.06;
    }
    if page.blocks.iter().any(|b| b.heading) {
        q += 0.06;
    }
    q -= (page.trackers as f32 * 0.035).min(0.25);
    let title_shouts = page.title.chars().filter(|c| c.is_uppercase()).count() * 10 > page.title.chars().filter(|c| c.is_alphabetic()).count() * 8;
    if title_shouts && page.title.len() > 12 {
        q -= 0.1;
    }
    (q.clamp(0.0, 1.0) * 255.0) as u8
}

fn two_letters(three: &str) -> &str {
    match three {
        "eng" => "en", "deu" => "de", "fra" => "fr", "spa" => "es", "ita" => "it", "nld" => "nl", "por" => "pt", "swe" => "sv", "dan" => "da", "nob" => "no", "fin" => "fi",
        "pol" => "pl", "ces" => "cs", "slk" => "sk", "hun" => "hu", "ron" => "ro", "tur" => "tr", "rus" => "ru", "ukr" => "uk", "bul" => "bg", "ell" => "el", "ara" => "ar",
        "heb" => "he", "pes" => "fa", "hin" => "hi", "ben" => "bn", "tam" => "ta", "tel" => "te", "tha" => "th", "vie" => "vi", "ind" => "id", "jpn" => "ja", "kor" => "ko",
        "cmn" => "zh", "hrv" => "hr", "srp" => "sr", "slv" => "sl", "est" => "et", "lit" => "lt", "lav" => "lv", "cat" => "ca", "epo" => "eo", "lat" => "la", "mkd" => "mk",
        "hye" => "hy", "kat" => "ka", "aze" => "az", "urd" => "ur", "nep" => "ne", "mar" => "mr", "guj" => "gu", "kan" => "kn", "mal" => "ml", "pan" => "pa", "khm" => "km",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = r#"<!doctype html><html lang="en-GB"><head><title>Sourdough &amp; patience</title>
      <meta name="description" content="How bread works."><meta property="article:published_time" content="2026-03-04T10:00:00Z">
      <meta property="og:image" content="/big.jpg"><link rel="canonical" href="/bread?utm_source=x"><link rel="alternate" type="application/rss+xml" href="/feed.xml">
      <script src="https://www.googletagmanager.com/gtag/js"></script></head>
      <body><nav><a href="/">Home</a><a href="/about">About</a></nav>
      <main><article><h1>Sourdough</h1><p>Flour and <a href="/water">water</a>, and then you wait.</p><p hidden>secret</p>
      <figure><img src="crumb.jpg" alt="A crumb" width="800" height="600"><figcaption>Open crumb after two days</figcaption></figure>
      <div class="share-buttons">Tweet this</div><img src="dot.gif" width="1" height="1" alt="dot">
      <p>Salt.<br>Heat.</p><ul><li><a href="/a">One</a></li></ul></article></main>
      <footer>© us <a href="https://elsewhere.org/x" rel="nofollow">ad</a></footer><script>alert("no")</script></body></html>"#;

    #[test]
    fn front_pages() {
        let is = |u: &str| is_a_front_page(&Url::parse(u).unwrap());
        assert!(["https://a.example/", "https://a.example/en", "https://a.example/pt-BR/"].iter().all(|u| is(u)));
        assert!(!["https://a.example/?p=2", "https://a.example/faq", "https://a.example/en/blog", "https://a.example/en-gbx"].iter().any(|u| is(u)));
    }

    #[test]
    fn lists_say_little() {
        let page = |text: String| Page { url: "https://a.example/x".into(), title: "Something".into(), blocks: vec![Block { heading: false, text }], ..Default::default() }.settle();
        let (told, list) = (page("Bread is made of flour, water and time. Wait for it. ".repeat(400)), page("zsh-common optional shells zstd optional utils ".repeat(600)));
        assert!(told.quality > list.quality + 80, "{} {}", told.quality, list.quality);
        let book = page("word ".repeat(200_000));
        assert!(book.blocks[0].text.len() <= MOST_TEXT && book.blocks[0].text.ends_with("word"));
    }

    #[test]
    fn a_page_is_what_is_on_it() {
        let url = Url::parse("https://bread.example/bread?utm_source=x").unwrap();
        let f = read(HTML, &url);
        let p = f.page.settle();
        assert_eq!((p.title.as_str(), p.lang.as_str(), p.published), ("Sourdough & patience", "en", 1_772_618_400));
        let text: Vec<_> = p.blocks.iter().map(|b| (b.heading, b.text.as_str())).collect();
        assert_eq!(text, [(true, "Sourdough"), (false, "Flour and water, and then you wait."), (false, "Open crumb after two days"), (false, "Salt. Heat.")]);
        assert_eq!(f.canonical.unwrap().as_str(), "https://bread.example/bread");
        assert_eq!(f.feeds[0].as_str(), "https://bread.example/feed.xml");
        assert_eq!(p.trackers, 1);
        assert_eq!(p.pictures.iter().map(|p| p.alt.as_str()).collect::<Vec<_>>(), ["Sourdough & patience", "A crumb. Open crumb after two days"]);
        let links: Vec<_> = f.links.iter().map(|l| (l.to.path(), l.furniture)).collect();
        assert_eq!(links, [("/", true), ("/about", true), ("/water", false), ("/a", false)]);
    }

    #[test]
    fn pages_can_say_no() {
        let url = Url::parse("https://a.example/").unwrap();
        let f = read(r#"<meta name="robots" content="NoIndex, nofollow"><body><a href="/x">x</a>"#, &url);
        assert!(f.no_index && f.no_follow && f.links.is_empty());
        assert_eq!(robots_says("none"), Asks { no_index: true, no_follow: true, ..Default::default() });
        assert_eq!(robots_says("index, follow"), Asks::default());
        assert!(robots_says("max-snippet:0").no_lines && robots_says("NoArchive").no_copy);
    }

    #[test]
    fn dates_in_many_coats() {
        let day = 1_772_582_400 + 43_200;
        for d in ["2026-03-04", "March 4, 2026", "4 March 2026", "2026-03-04T12:00:00Z", "Wed, 04 Mar 2026 12:00:00 GMT"] {
            assert_eq!(date(d), Some(day), "{d}");
        }
        let f = read("<p>hi there", &Url::parse("https://a.example/2026/03/04/post").unwrap());
        assert_eq!(f.page.published, day);
    }
}
