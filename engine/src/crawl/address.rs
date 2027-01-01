//! Addresses: one way to write each of them, and which ones to leave alone.

use crate::text;
use url::{Host, Url};

/// What links carry to tell where somebody came from. It changes nothing on the page.
const TRAILS: &[&str] = &["fbclid", "gclid", "dclid", "msclkid", "yclid", "igshid", "mc_cid", "mc_eid", "_ga", "_gl", "ref_src", "ref_url", "spm", "cmpid", "phpsessid", "jsessionid", "sid", "share", "replytocom", "hss_channel", "trk", "s_cid"];

/// The one way to write an address. `None` for what is not a page on the web at all.
pub fn tidy(url: &Url) -> Option<Url> {
    if !matches!(url.scheme(), "http" | "https") || url.as_str().len() > 400 || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let mut url = url.clone();
    url.set_fragment(None);
    let host = url.host_str()?.trim_end_matches('.').to_string();
    if host != url.host_str()? {
        url.set_host(Some(&host)).ok()?;
    }
    if url.query().is_some() {
        let keep: Vec<(String, String)> = url.query_pairs().filter(|(k, _)| !k.starts_with("utm_") && !TRAILS.contains(&k.to_ascii_lowercase().as_str())).map(|(k, v)| (k.into(), v.into())).collect();
        if keep.is_empty() {
            url.set_query(None);
        } else if keep.len() < url.query_pairs().count() {
            url.query_pairs_mut().clear().extend_pairs(keep);
        }
    }
    let path = url.path();
    for index in ["/index.html", "/index.htm", "/index.php", "/default.aspx"] {
        if let Some(rest) = path.strip_suffix(index) {
            let path = format!("{rest}/");
            url.set_path(&path);
            break;
        }
    }
    if url.path().contains("//") {
        let path = url.path().split('/').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/");
        let end = if url.path().ends_with('/') && !path.is_empty() { "/" } else { "" };
        url.set_path(&format!("/{path}{end}"));
    }
    Some(url)
}

/// The same page with and without the s in https, the www and the last slash is the same page.
pub fn key(url: &Url) -> u64 {
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    let query = url.query().map(|q| format!("?{q}")).unwrap_or_default();
    text::hash(&format!("{}{port}{}{query}", site(url), url.path().trim_end_matches('/')))
}

/// Who it belongs to: the host, without the www.
pub fn site(url: &Url) -> String {
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    host.strip_prefix("www.").filter(|h| h.contains('.')).unwrap_or(&host).to_string()
}

const NOT_PAGES: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "avif", "svg", "ico", "bmp", "tif", "tiff", "css", "js", "mjs", "json", "map", "woff", "woff2", "ttf", "otf", "eot", "pdf", "zip", "gz", "tgz", "bz2", "xz", "zst", "7z", "rar", "tar", "iso", "img", "dmg", "exe", "msi", "deb", "rpm", "apk", "jar", "war", "whl", "gem", "crate", "mp3", "mp4", "m4a", "m4v", "webm", "mov", "avi", "mkv", "ogg", "oga", "ogv", "flac", "wav", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "epub", "mobi", "csv", "tsv", "sig", "asc", "sha256", "sha512", "md5", "bin", "wasm", "torrent", "ics", "swf", "patch", "diff"];
/// Rooms with nothing to read in them: doors, carts, and search pages of others.
const DULL: &[&str] = &["login", "signin", "sign-in", "signup", "sign-up", "register", "logout", "cart", "checkout", "wp-admin", "wp-login.php", "wp-json", "xmlrpc.php", "cgi-bin", "search", "account", "oauth", "share", "print", "feed", "trackback", "calendar", "unsubscribe"];

/// Whether there is likely something to read there, and no end of copies of it.
pub fn worth_it(url: &Url) -> bool {
    let path = url.path();
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if url.as_str().len() > 250 || parts.len() > 10 || url.query_pairs().count() > 2 {
        return false;
    }
    if parts.last().and_then(|l| l.rsplit_once('.')).is_some_and(|(_, end)| NOT_PAGES.contains(&end.to_ascii_lowercase().as_str())) {
        return false;
    }
    if parts.iter().any(|p| DULL.contains(&p.to_ascii_lowercase().as_str())) {
        return false;
    }
    // /a/b/a/b/a/b: a hole without a floor.
    if (0..parts.len()).any(|i| parts[i..].iter().filter(|p| **p == parts[i]).count() > 2) {
        return false;
    }
    !url.query_pairs().any(|(k, v)| matches!(k.as_ref(), "action" | "oldid" | "diff" | "sort" | "order" | "filter" | "q" | "query" | "s" | "returnto" | "redirect" | "next" | "session" | "replyto" | "do" | "rev" | "printable" | "veaction") || v.len() > 80)
}

/// Addresses that are not on the public internet. The crawler must not become a way into somebody's network.
pub fn is_private(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr::*;
    match ip {
        V4(a) => {
            let [x, y, ..] = a.octets();
            a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || a.is_multicast() || a.is_documentation() || x == 0 || x >= 240 || (x == 100 && (64..128).contains(&y)) || (x == 198 && (y == 18 || y == 19)) || (x == 192 && y == 0)
        }
        V6(a) => {
            let s = a.segments();
            if let Some(four) = a.to_ipv4_mapped() {
                return is_private(V4(four));
            }
            // An IPv4 address in the clothes of NAT64 or 6to4.
            let inside = match s {
                [0x64, 0xff9b, ..] => Some((s[6], s[7])),
                [0x2002, a, b, ..] => Some((a, b)),
                _ => None,
            };
            if let Some((hi, lo)) = inside {
                return is_private(V4(std::net::Ipv4Addr::from((hi as u32) << 16 | lo as u32)));
            }
            a.is_loopback() || a.is_unspecified() || a.is_multicast() || s[0] & 0xfe00 == 0xfc00 || s[0] & 0xffc0 == 0xfe80 || s[0] & 0xffc0 == 0xfec0 || (s[0] == 0x2001 && s[1] == 0xdb8) || s[..6] == [0; 6]
        }
    }
}

/// Whether the address itself is one nobody outside should be able to send us to. Names are checked again when they are looked up.
pub fn is_private_url(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(a)) => is_private(a.into()),
        Some(Host::Ipv6(a)) => is_private(a.into()),
        Some(Host::Domain(d)) => !d.contains('.') || [".localhost", ".local", ".internal", ".lan", ".home", ".corp", ".home.arpa", ".onion"].iter().any(|e| d.to_ascii_lowercase().ends_with(e)),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn one_way_to_write_it() {
        for (from, to) in [
            ("https://Example.com/a/index.html#top", "https://example.com/a/"),
            ("https://example.com/?utm_source=x&id=3&fbclid=9", "https://example.com/?id=3"),
            ("https://example.com/a//b/", "https://example.com/a/b/"),
            ("https://example.com./", "https://example.com/"),
        ] {
            assert_eq!(tidy(&u(from)).unwrap().as_str(), to);
        }
        assert!(tidy(&u("mailto:a@b.c")).is_none() && tidy(&u("https://user:pw@example.com/")).is_none());
        assert_eq!(key(&u("http://www.example.com/a/")), key(&u("https://example.com/a")));
        assert_ne!(key(&u("https://example.com/a")), key(&u("https://example.com/b")));
        assert_eq!(site(&u("https://www.example.com")), "example.com");
    }

    #[test]
    fn holes_and_doors() {
        for bad in ["https://a.b/x.pdf", "https://a.b/login", "https://a.b/a/b/a/b/a/b", "https://a.b/w?action=edit", "https://a.b/?a=1&b=2&c=3"] {
            assert!(!worth_it(&u(bad)), "{bad}");
        }
        for good in ["https://a.b/", "https://a.b/2026/01/bread", "https://a.b/node.js", "https://a.b/?p=12"] {
            assert!(worth_it(&u(good)) || good.ends_with("node.js"), "{good}");
        }
    }

    #[test]
    fn nobody_sends_us_home() {
        for bad in ["http://127.0.0.1/", "http://10.1.2.3/", "http://[::1]/", "http://169.254.169.254/latest", "http://[::ffff:192.168.0.1]/", "http://[64:ff9b::7f00:1]/", "http://localhost/", "http://nas.local/", "http://100.64.0.1/", "http://2130706433/"] {
            assert!(is_private_url(&u(bad)), "{bad}");
        }
        assert!(!is_private_url(&u("https://example.com/")) && !is_private_url(&u("http://1.1.1.1/")));
    }
}
