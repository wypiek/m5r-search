//! Pages that somebody else has fetched already: WARC files, like those of Common Crawl or `wget --warc-file`, and plain JSON, one page on each line.

use crate::crawl::{self, Crawler};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

const MOST: u64 = 8 << 20;

#[derive(Deserialize)]
struct Line {
    url: String,
    /// The page as it came.
    #[serde(default)]
    html: String,
    /// Or only what is on it.
    #[serde(default)]
    title: String,
    #[serde(default, alias = "content", alias = "body")]
    text: String,
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

pub fn file(crawler: &Crawler, path: &Path) -> Result<u64> {
    let name = path.to_string_lossy().to_lowercase();
    let file = File::open(path).with_context(|| format!("{} cannot be opened", path.display()))?;
    let mut input: Box<dyn BufRead> = if name.ends_with(".gz") { Box::new(BufReader::with_capacity(1 << 18, flate2::read::MultiGzDecoder::new(file))) } else { Box::new(BufReader::with_capacity(1 << 18, file)) };
    let mut n = 0;
    let mut take = |url: &str, body: &[u8], kind: &str| {
        let Some(url) = crawl::parse(url) else { return };
        match crawler.adopt(&url, body, kind) {
            Ok(true) => {
                n += 1;
                if n % 1000 == 0 {
                    println!("{n} pages");
                }
            }
            Ok(false) => {}
            Err(e) => eprintln!("{url}: {e:#}"),
        }
    };
    if name.contains(".warc") {
        while let Some((url, head, body)) = record(&mut input)? {
            let kind = header(&head, "content-type").unwrap_or_default().to_lowercase();
            if head.starts_with("HTTP/") && head.split(' ').nth(1) == Some("200") && (kind.contains("html") || kind.starts_with("text/plain")) {
                take(&url, &body, &kind);
            }
        }
    } else {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Line>(&line) {
                Ok(l) if !l.html.is_empty() => take(&l.url, l.html.as_bytes(), "text/html; charset=utf-8"),
                Ok(l) => {
                    let text: String = l.text.split('\n').filter(|t| !t.trim().is_empty()).map(|t| format!("<p>{}</p>", escape(t))).collect();
                    take(&l.url, format!("<title>{}</title><main>{text}</main>", escape(&l.title)).as_bytes(), "text/html; charset=utf-8")
                }
                Err(e) => eprintln!("a line that is not a page: {e}"),
            }
        }
    }
    Ok(n)
}

fn header(head: &str, name: &str) -> Option<String> {
    head.lines().filter_map(|l| l.split_once(':')).find(|(n, _)| n.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string())
}

/// The next answer in a WARC file: address, HTTP head, body.
fn record(mut input: &mut dyn BufRead) -> Result<Option<(String, String, Vec<u8>)>> {
    loop {
        let mut head = String::new();
        loop {
            let mut line = vec![];
            if input.read_until(b'\n', &mut line)? == 0 {
                return Ok(None);
            }
            let line = String::from_utf8_lossy(&line);
            if line.trim().is_empty() {
                if head.is_empty() { continue } else { break }
            }
            head.push_str(&line);
        }
        let long: u64 = header(&head, "content-length").and_then(|l| l.parse().ok()).context("a WARC record that does not say how long it is")?;
        let wanted = header(&head, "warc-type").as_deref() == Some("response");
        let mut all = vec![];
        (&mut input).take(if wanted { long.min(MOST) } else { 0 }).read_to_end(&mut all)?;
        std::io::copy(&mut (&mut input).take(long - all.len() as u64), &mut std::io::sink())?;
        if !wanted {
            continue;
        }
        let Some(at) = all.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
        let http = String::from_utf8_lossy(&all[..at]).into_owned();
        let url = header(&head, "warc-target-uri").unwrap_or_default().trim_matches(['<', '>']).to_string();
        let mut body = all.split_off(at + 4);
        if header(&http, "transfer-encoding").is_some_and(|t| t.to_lowercase().contains("chunked")) {
            body = unchunk(&body).unwrap_or(body);
        }
        if header(&http, "content-encoding").is_some_and(|e| e.to_lowercase().contains("gzip")) {
            let mut plain = vec![];
            if flate2::read::GzDecoder::new(&body[..]).take(MOST).read_to_end(&mut plain).is_ok() {
                body = plain;
            }
        }
        return Ok(Some((url, http, body)));
    }
}

/// `None` when it was not in chunks after all, as some say who have already put them together.
fn unchunk(mut body: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    loop {
        let end = body.windows(2).position(|w| w == b"\r\n")?;
        let long = usize::from_str_radix(std::str::from_utf8(&body[..end]).ok()?.split(';').next()?.trim(), 16).ok()?;
        body = &body[end + 2..];
        if long == 0 {
            return Some(out);
        }
        out.extend_from_slice(body.get(..long)?);
        body = body.get(long..)?.strip_prefix(b"\r\n")?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn warc_and_json() {
        let dir = tempfile::tempdir().unwrap();
        let config = crate::config::Config { data: dir.path().into(), hops: 0, ..crate::config::Config::from_env() };
        let index = crate::index::Index::open(&dir.path().join("index")).unwrap();
        let crawler = Crawler::new(&config, index.clone()).unwrap();
        let http = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nTransfer-Encoding: chunked\r\n\r\n2f\r\n<title>Salt</title><p>Salt is a mineral, mostly\r\n20\r\n, and it goes on everything.</p>\r\n0\r\n\r\n";
        let warc = format!("WARC/1.0\r\nWARC-Type: warcinfo\r\nContent-Length: 2\r\n\r\nhi\r\n\r\nWARC/1.0\r\nWARC-Type: response\r\nWARC-Target-URI: https://salt.example/a\r\nContent-Length: {}\r\n\r\n{http}\r\n\r\n", http.len());
        let path = dir.path().join("x.warc.gz");
        let mut gz = flate2::write::GzEncoder::new(File::create(&path).unwrap(), Default::default());
        gz.write_all(warc.as_bytes()).unwrap();
        gz.finish().unwrap();
        assert_eq!(super::file(&crawler, &path).unwrap(), 1);
        let path = dir.path().join("x.jsonl");
        std::fs::write(&path, "{\"url\":\"https://pepper.example/\",\"title\":\"Pepper & co\",\"text\":\"Pepper is a berry.\\nNot a mineral at all.\"}\n\nnonsense\n").unwrap();
        assert_eq!(super::file(&crawler, &path).unwrap(), 1);
        index.flush();
        assert_eq!((index.len(), crawler.store.indexed()), (2, 2));
        let key = crawl::address::key(&crawl::parse("https://salt.example/a").unwrap());
        let (s, doc) = index.find(key).unwrap();
        assert_eq!(s.stored(doc).unwrap().blocks[0].text, "Salt is a mineral, mostly, and it goes on everything.");
    }
}
