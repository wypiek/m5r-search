//! Lists of pages: RSS, Atom, and sitemaps. All three are XML that is right most of the time.

use quick_xml::Reader;
use quick_xml::events::Event;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Entry {
    pub url: String,
    pub title: String,
    pub date: i64,
}

#[derive(Debug, Default, PartialEq)]
pub struct List {
    pub pages: Vec<Entry>,
    /// More lists.
    pub sitemaps: Vec<String>,
}

const MOST: usize = 50_000;

pub fn read(text: &str) -> List {
    let mut out = List::default();
    let mut reader = Reader::from_str(text.trim_start_matches('\u{feff}').trim_start());
    let c = reader.config_mut();
    c.check_end_names = false;
    c.allow_unmatched_ends = true;
    let mut now: Option<Entry> = None;
    let mut is_sitemap = false;
    let mut said = String::new();
    while out.pages.len() + out.sitemaps.len() < MOST {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                said.clear();
                match e.local_name().as_ref() {
                    b"item" | b"entry" | b"url" => now = Some(Entry::default()),
                    b"sitemap" => {
                        now = Some(Entry::default());
                        is_sitemap = true;
                    }
                    // Atom keeps its links in an attribute.
                    b"link" => {
                        let get = |name: &str| e.try_get_attribute(name).ok().flatten().and_then(|a| a.unescape_value().ok()).map(|v| v.into_owned());
                        if let (Some(now), Some(href)) = (&mut now, get("href"))
                            && (now.url.is_empty() || get("rel").as_deref() == Some("alternate"))
                            && !matches!(get("rel").as_deref(), Some("self" | "enclosure" | "replies" | "edit"))
                        {
                            now.url = href;
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(t)) => said.push_str(&t.decode().unwrap_or_default()),
            Ok(Event::CData(t)) => said.push_str(&t.decode().unwrap_or_default()),
            Ok(Event::GeneralRef(r)) => match r.resolve_char_ref() {
                Ok(Some(c)) => said.push(c),
                _ => said.push_str(quick_xml::escape::resolve_predefined_entity(&r.decode().unwrap_or_default()).unwrap_or(" ")),
            },
            Ok(Event::End(e)) => {
                let text = said.trim();
                let name = e.local_name();
                if let Some(now) = &mut now
                    && !text.is_empty()
                {
                    match name.as_ref() {
                        // image:loc is not the page.
                        b"loc" if e.name().as_ref() == b"loc" => now.url = text.into(),
                        b"link" if now.url.is_empty() => now.url = text.into(),
                        b"guid" if now.url.is_empty() && text.starts_with("http") => now.url = text.into(),
                        b"title" if now.title.is_empty() => now.title = text.split_whitespace().collect::<Vec<_>>().join(" "),
                        b"pubDate" | b"published" | b"lastmod" => now.date = crate::page::date(text).unwrap_or(now.date),
                        b"updated" | b"date" if now.date == 0 => now.date = crate::page::date(text).unwrap_or(0),
                        _ => {}
                    }
                }
                said.clear();
                if matches!(name.as_ref(), b"item" | b"entry" | b"url" | b"sitemap")
                    && let Some(done) = now.take()
                    && !done.url.is_empty()
                {
                    if std::mem::take(&mut is_sitemap) { out.sitemaps.push(done.url) } else { out.pages.push(done) }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rss_and_atom() {
        let rss = r#"<?xml version="1.0"?><rss><channel><title>Blog</title><link>https://a.b/</link><item><title>Bread &amp; <![CDATA[butter]]></title><link>https://a.b/1?x=1&amp;y=2</link><pubDate>Wed, 04 Mar 2026 12:00:00 GMT</pubDate></item><item><guid>https://a.b/2</guid></item></channel></rss>"#;
        let l = read(rss);
        assert_eq!(l.pages[0], Entry { url: "https://a.b/1?x=1&y=2".into(), title: "Bread & butter".into(), date: 1_772_625_600 });
        assert_eq!(l.pages[1].url, "https://a.b/2");
        let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><link href="https://a.b/" /><entry><title>Salt</title><link rel="self" href="https://a.b/self"/><link href="/3"/><updated>2026-03-04T12:00:00Z</updated></entry></feed>"#;
        assert_eq!(read(atom).pages, [Entry { url: "/3".into(), title: "Salt".into(), date: 1_772_625_600 }]);
    }

    #[test]
    fn sitemaps() {
        let l = read(r#"<urlset><url><loc> https://a.b/1 </loc><lastmod>2026-03-04</lastmod><image:image><image:loc>https://a.b/1.jpg</image:loc></image:image></url></urlset>"#);
        assert_eq!((l.pages[0].url.as_str(), l.pages[0].date), ("https://a.b/1", 1_772_625_600));
        let l = read("<sitemapindex><sitemap><loc>https://a.b/s1.xml</loc></sitemap></sitemapindex>");
        assert_eq!(l.sitemaps, ["https://a.b/s1.xml"]);
        assert_eq!(read("not xml < at all"), List::default());
    }
}
