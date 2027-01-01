//! Everything that can be set from outside. All of it has a sensible value already.

use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub host: String,
    pub data: PathBuf,
    /// The built site. Without it there is only the API.
    pub web: PathBuf,
    pub seeds: PathBuf,
    pub crawl: bool,
    /// So many pages in the index, and no more.
    pub max_pages: u64,
    pub pages_per_site: u64,
    /// How many sites away from the list of seeds. 0 stays on the list.
    pub hops: u32,
    /// Seconds between two visits to the same site, at least.
    pub delay: f64,
    pub workers: usize,
    pub agent: String,
    /// Empty: nobody can change anything over the web.
    pub admin_key: String,
    pub allow_private: bool,
    /// Keep only pages in these languages. Empty: all of them.
    pub langs: Vec<String>,
    /// Requests a minute from one address.
    pub per_minute: u32,
}

fn get(name: &str) -> Option<String> {
    env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}
fn number<T: std::str::FromStr>(name: &str, otherwise: T) -> T {
    match get(name) {
        None => otherwise,
        Some(v) => v.replace('_', "").parse().unwrap_or_else(|_| {
            eprintln!("{name}={v} is not a number, so it stays as it was");
            otherwise
        }),
    }
}
fn on(name: &str, otherwise: bool) -> bool {
    get(name).map_or(otherwise, |v| matches!(v.to_lowercase().as_str(), "1" | "on" | "yes" | "true"))
}

impl Config {
    pub fn from_env() -> Self {
        let contact = get("CONTACT").map(|c| format!("; +{c}")).unwrap_or_default();
        Self {
            port: number("PORT", 8038),
            host: get("HOST").unwrap_or("127.0.0.1".into()),
            data: get("DATA").unwrap_or("data".into()).into(),
            web: get("WEB").unwrap_or("../web/dist".into()).into(),
            seeds: get("SEEDS").unwrap_or("../seeds/sites.txt".into()).into(),
            crawl: on("CRAWL", true),
            max_pages: number("MAX_PAGES", 250_000),
            pages_per_site: number("PAGES_PER_SITE", 5_000).max(1),
            hops: number("HOPS", 2),
            delay: number("DELAY", 1.0f64).max(0.0),
            workers: number("WORKERS", 24usize).clamp(1, 512),
            agent: get("USER_AGENT").unwrap_or(format!("Mozilla/5.0 (compatible; m5r-search/{}{contact})", env!("CARGO_PKG_VERSION"))),
            admin_key: get("ADMIN_KEY").unwrap_or_default(),
            allow_private: on("ALLOW_PRIVATE", false),
            langs: get("LANGS").map(|l| l.split([',', ' ']).filter(|l| !l.is_empty()).map(|l| l.to_lowercase()).collect()).unwrap_or_default(),
            per_minute: number("PER_MINUTE", 240),
        }
    }

    /// The name robots.txt files may call us by.
    pub fn bot(&self) -> String {
        let name = self.agent.split("compatible;").nth(1).unwrap_or(&self.agent).trim();
        name.split(['/', ' ', ';', ')']).next().unwrap_or("m5r-search").to_lowercase()
    }
}
