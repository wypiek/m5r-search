//! m5r-search: a search engine in one program. It goes around the web, remembers what it has seen, and finds it again.

mod api;
mod config;
mod crawl;
mod import;
mod index;
mod page;
mod pictures;
mod rank;
mod search;
mod text;

use anyhow::{Context, Result, bail};
use config::Config;
use crawl::Crawler;
use index::Index;
use search::{Ask, Search};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

const HELP: &str = "m5r-search [serve]           goes around the web and answers questions
m5r-search search WORDS...   asks the index from here
m5r-search import FILE...    takes in .warc, .warc.gz, .jsonl or .jsonl.gz
m5r-search health            whether it is running (for Docker)

Everything else is set with environment variables. The README has the list.";

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn main() -> Result<()> {
    let config = Config::from_env();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("serve") => tokio::runtime::Runtime::new()?.block_on(serve(config)),
        Some("search") => ask(&config, &args[1..].join(" ")),
        Some("import") => import_all(&config, &args[1..]),
        Some("health") => health(&config),
        _ => {
            println!("{HELP}");
            Ok(())
        }
    }
}

/// Two programs writing to one index would make a mess of it.
fn lock(config: &Config) -> Result<std::fs::File> {
    std::fs::create_dir_all(&config.data).with_context(|| format!("{} cannot be made", config.data.display()))?;
    let file = std::fs::File::create(config.data.join("lock")).with_context(|| format!("{} cannot be written to", config.data.display()))?;
    if file.try_lock().is_err() {
        bail!("another m5r-search is using {}. Stop that one first", config.data.display());
    }
    Ok(file)
}

fn weights_file(config: &Config) -> PathBuf {
    config.data.join("weights")
}

fn open(config: &Config) -> Result<Arc<Search>> {
    let index = Index::open(&config.data.join("index"))?;
    if let Some(weights) = std::fs::read(weights_file(config)).ok().and_then(|b| postcard::from_bytes::<HashMap<u64, u8>>(&b).ok()) {
        index.set_weights(weights);
    }
    Ok(Search::new(index))
}

fn weigh(config: &Config, crawler: &Crawler, search: &Search) -> Result<()> {
    let weights = rank::weigh(&crawler.store)?;
    let half = weights_file(config).with_extension("half");
    std::fs::write(&half, postcard::to_stdvec(&weights)?)?;
    std::fs::rename(half, weights_file(config))?;
    search.index.set_weights(weights);
    Ok(())
}

async fn serve(config: Config) -> Result<()> {
    let _lock = lock(&config)?;
    let search = open(&config)?;
    let crawler = Crawler::new(&config, search.index.clone())?;
    let pictures = pictures::Pictures::new(config.data.join("pictures"), crawl::fetch::Fetcher::new(&config)?)?;

    {
        let search = search.clone();
        std::thread::Builder::new().name("learner".into()).spawn(move || {
            loop {
                let started = Instant::now();
                search.learner.learn(&search.index);
                // The more there is to learn, the longer the break.
                std::thread::sleep((started.elapsed() * 20).max(Duration::from_secs(10)));
            }
        })?;
    }
    if config.crawl {
        {
            let (config, crawler, search) = (config.clone(), crawler.clone(), search.clone());
            std::thread::Builder::new().name("weigher".into()).spawn(move || {
                let (mut then, mut at) = (0, Instant::now());
                loop {
                    std::thread::sleep(Duration::from_secs(20));
                    let pages = crawler.store.indexed();
                    let grown = pages > then + then / 5 + 50;
                    if grown || at.elapsed() > Duration::from_secs(6 * 3600) {
                        if let Err(e) = weigh(&config, &crawler, &search) {
                            eprintln!("could not weigh the pages: {e:#}");
                        }
                        (then, at) = (pages, Instant::now());
                    }
                }
            })?;
        }
        {
            let (seeds, crawler) = (config.seeds.clone(), crawler.clone());
            std::thread::Builder::new().name("seeds".into()).spawn(move || watch_seeds(&seeds, &crawler))?;
        }
        tokio::spawn(crawler.clone().run());
    }

    let address: SocketAddr = format!("{}:{}", config.host, config.port).parse().context("HOST and PORT do not make an address")?;
    let app = api::App::new(config.clone(), search.clone(), crawler, pictures);
    let listener = tokio::net::TcpListener::bind(address).await.with_context(|| format!("{address} is taken"))?;
    println!("m5r-search is at http://{address} with {} pages", search.index.len());
    let server = axum::serve(listener, api::routes(app).into_make_service_with_connect_info::<SocketAddr>());
    tokio::select! {
        r = server.into_future() => r?,
        _ = goodbye() => println!("Writing down the last pages."),
    }
    tokio::task::spawn_blocking(move || search.index.flush()).await?;
    Ok(())
}

async fn goodbye() {
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signals");
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

/// The list of places to begin with can be changed while we are running.
fn watch_seeds(file: &Path, crawler: &Crawler) {
    let mut read: Option<SystemTime> = None;
    loop {
        match std::fs::metadata(file).and_then(|m| m.modified()) {
            Ok(at) if read != Some(at) => {
                match crawler.read_seeds(file) {
                    Ok(n) if n > 0 => println!("{n} new places to begin from {}", file.display()),
                    Err(e) => eprintln!("{} cannot be read: {e:#}", file.display()),
                    _ => {}
                }
                read = Some(at);
            }
            Err(e) if read.is_none() => {
                eprintln!("there is no list of places to begin at {}: {e}", file.display());
                read = Some(SystemTime::UNIX_EPOCH);
            }
            _ => {}
        }
        std::thread::sleep(Duration::from_secs(30));
    }
}

fn ask(config: &Config, text: &str) -> Result<()> {
    let search = open(config)?;
    search.learner.learn(&search.index);
    let answer = search.ask(&Ask { text: text.into(), per_page: 10, safe: true, ..Default::default() });
    let flat = |p: &[search::snippet::Piece]| p.iter().map(|p| if p.hit { format!("\x1b[1m{}\x1b[0m", p.text) } else { p.text.clone() }).collect::<String>();
    println!("{} pages in {:.1} ms{}", answer.total, answer.took, answer.instead.as_ref().or(answer.meant.as_ref()).map(|i| format!(", {i}?")).unwrap_or_default());
    for h in &answer.hits {
        println!("\n{}\n\x1b[2m{}\x1b[0m\n{}", flat(&h.title), h.url, flat(&h.text));
    }
    Ok(())
}

fn import_all(config: &Config, files: &[String]) -> Result<()> {
    if files.is_empty() {
        bail!("which files?");
    }
    let _lock = lock(config)?;
    let search = open(config)?;
    let crawler = Crawler::new(config, search.index.clone())?;
    for file in files {
        println!("{file}: {} pages", import::file(&crawler, Path::new(file))?);
    }
    search.index.flush();
    weigh(config, &crawler, &search)
}

fn health(config: &Config) -> Result<()> {
    let mut stream = std::net::TcpStream::connect_timeout(&format!("127.0.0.1:{}", config.port).parse()?, Duration::from_secs(3))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(b"GET /api/health HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    if !answer.contains("200 OK") {
        bail!("it is not well");
    }
    Ok(())
}
