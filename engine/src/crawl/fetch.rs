//! Getting one thing from the web, without being tricked into getting something else.

use super::address;
use crate::config::Config;
use anyhow::{Result, bail};
use futures_util::StreamExt;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, ACCEPT_LANGUAGE, CONTENT_TYPE, ETAG, HeaderMap, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED, LOCATION, RETRY_AFTER};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use url::Url;

#[derive(Clone)]
pub struct Fetcher {
    client: reqwest::Client,
    allow_private: bool,
}

#[derive(Debug)]
pub enum Got {
    Page { body: Vec<u8>, kind: String, etag: String, modified: String, robots: String },
    /// Nothing new since last time.
    Same,
    Moved(Url),
    /// What the site said instead, and how long it wants to be left alone.
    No { status: u16, wait: Option<u64> },
}

/// Looks up names, and does not tell when the answer is an address in somebody's own network.
struct OnlyPublic {
    allow_private: bool,
}

impl Resolve for OnlyPublic {
    fn resolve(&self, name: Name) -> Resolving {
        let allow = self.allow_private;
        Box::pin(async move {
            let all: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| allow || !address::is_private(a.ip())).collect();
            if all.is_empty() {
                return Err(format!("{} is not on the public internet", name.as_str()).into());
            }
            Ok(Box::new(all.into_iter()) as Addrs)
        })
    }
}

impl Fetcher {
    pub fn new(config: &Config) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(&config.agent)
            .dns_resolver(Arc::new(OnlyPublic { allow_private: config.allow_private }))
            // Every step of a redirect is looked at, so none is taken without us.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .pool_max_idle_per_host(1)
            .pool_idle_timeout(Duration::from_secs(20))
            .build()?;
        Ok(Self { client, allow_private: config.allow_private })
    }

    pub async fn get(&self, url: &Url, accept: &str, etag: &str, modified: &str, most: usize) -> Result<Got> {
        if !self.allow_private && address::is_private_url(url) {
            bail!("{url} is not on the public internet");
        }
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, accept.parse()?);
        headers.insert(ACCEPT_LANGUAGE, "en;q=0.8, *;q=0.5".parse()?);
        if let (false, Ok(v)) = (etag.is_empty(), etag.parse()) {
            headers.insert(IF_NONE_MATCH, v);
        }
        if let (false, Ok(v)) = (modified.is_empty(), modified.parse()) {
            headers.insert(IF_MODIFIED_SINCE, v);
        }
        let answer = self.client.get(url.clone()).headers(headers).send().await?;
        let status = answer.status();
        let header = |name| answer.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        if status.as_u16() == 304 {
            return Ok(Got::Same);
        }
        if status.is_redirection() {
            return match url.join(&header(LOCATION)).ok().and_then(|u| address::tidy(&u)) {
                Some(to) if !header(LOCATION).is_empty() => Ok(Got::Moved(to)),
                _ => Ok(Got::No { status: 404, wait: None }),
            };
        }
        if !status.is_success() {
            let wait = header(RETRY_AFTER);
            let wait = wait.parse().ok().or_else(|| crate::page::date(&wait).map(|d| (d - crate::now()).max(0) as u64));
            return Ok(Got::No { status: status.as_u16(), wait });
        }
        let (kind, etag, modified) = (header(CONTENT_TYPE).to_lowercase(), header(ETAG), header(LAST_MODIFIED));
        let robots = answer.headers().get_all("x-robots-tag").iter().filter_map(|v| v.to_str().ok()).collect::<Vec<_>>().join(",");
        let mut body = Vec::new();
        let mut stream = answer.bytes_stream();
        while let Some(some) = stream.next().await {
            let some = some?;
            let room = most - body.len();
            body.extend_from_slice(&some[..some.len().min(room)]);
            if body.len() >= most {
                break;
            }
        }
        Ok(Got::Page { body, kind, etag, modified, robots })
    }
}

/// Bytes to text: what the header says, or the page, or what it looks like.
pub fn decode(body: &[u8], kind: &str) -> String {
    let named = |text: &str| {
        let at = text.find("charset=")?;
        let name: String = text[at + 8..].trim_start_matches(['"', '\'', ' ']).chars().take_while(|c| c.is_ascii_alphanumeric() || "-_:".contains(*c)).collect();
        encoding_rs::Encoding::for_label(name.as_bytes())
    };
    let head = String::from_utf8_lossy(&body[..body.len().min(2048)]).to_ascii_lowercase();
    let encoding = encoding_rs::Encoding::for_bom(body).map(|b| b.0).or_else(|| named(kind)).or_else(|| named(&head)).or_else(|| {
        let at = head.find("encoding=\"").filter(|_| head.trim_start().starts_with("<?xml"))?;
        encoding_rs::Encoding::for_label(head[at + 10..].split('"').next()?.as_bytes())
    });
    // Cut off in the middle of a letter is still UTF-8.
    let is_utf8 = || std::str::from_utf8(body).map_or_else(|e| body.len() > 1000 && e.error_len().is_none() || e.valid_up_to() > 200_000, |_| true);
    let encoding = encoding.unwrap_or(if is_utf8() { encoding_rs::UTF_8 } else { encoding_rs::WINDOWS_1252 });
    encoding.decode(body).0.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters() {
        assert_eq!(decode("Café".as_bytes(), "text/html"), "Café");
        assert_eq!(decode(b"Caf\xe9", "text/html"), "Café");
        assert_eq!(decode(b"Caf\xe9", "text/html; charset=ISO-8859-1"), "Café");
        assert!(decode(b"<meta charset=\"windows-1251\">\xcf\xf0\xe8\xe2\xe5\xf2", "text/html").ends_with("Привет"));
        assert_eq!(decode("\u{feff}Ü".as_bytes(), ""), "Ü");
    }
}
