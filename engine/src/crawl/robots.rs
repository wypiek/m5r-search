//! robots.txt: what a site asks of its visitors. (RFC 9309, and `crawl-delay`, which everybody writes and nobody specified.)

#[derive(Debug, Default, Clone)]
pub struct Robots {
    rules: Vec<(bool, String)>,
    pub delay: Option<f64>,
    pub sitemaps: Vec<String>,
}

impl Robots {
    /// Takes the group that names us, or the one for everybody.
    pub fn parse(text: &str, bot: &str) -> Self {
        let mut ours: Option<Self> = None;
        let mut everybody = Self::default();
        let mut sitemaps = vec![];
        // Whom the rules being read are for. Several names in a row share one group.
        let (mut for_us, mut for_all, mut naming) = (false, false, false);
        for line in text.trim_start_matches('\u{feff}').lines().take(20_000) {
            let line = line.split('#').next().unwrap_or("");
            let Some((name, value)) = line.split_once(':') else { continue };
            let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
            match name.as_str() {
                "user-agent" => {
                    if !naming {
                        (for_us, for_all) = (false, false);
                    }
                    naming = true;
                    let who = value.split('/').next().unwrap_or("").trim().to_ascii_lowercase();
                    for_all |= who == "*";
                    if !who.is_empty() && who != "*" && who == bot {
                        for_us = true;
                        ours.get_or_insert_default();
                    }
                }
                "sitemap" => sitemaps.push(value.to_string()),
                "allow" | "disallow" | "crawl-delay" => {
                    naming = false;
                    let add = |r: &mut Self| match name.as_str() {
                        "crawl-delay" => r.delay = value.parse().ok().filter(|d: &f64| d.is_finite() && *d >= 0.0).or(r.delay),
                        // An empty disallow forbids nothing.
                        _ if value.is_empty() => {}
                        _ => r.rules.push((name == "allow", plain(value))),
                    };
                    if for_us && let Some(r) = &mut ours {
                        add(r)
                    }
                    if for_all {
                        add(&mut everybody)
                    }
                }
                _ => {}
            }
        }
        Self { sitemaps, ..ours.unwrap_or(everybody) }
    }

    /// The longest rule that fits decides. When two are as long, the friendlier one.
    pub fn allows(&self, path: &str) -> bool {
        let path = plain(path);
        if path == "/robots.txt" {
            return true;
        }
        self.rules.iter().filter(|(_, rule)| fits(rule, &path)).max_by_key(|(allow, rule)| (rule.len(), *allow)).is_none_or(|(allow, _)| *allow)
    }
}

/// %7E and ~ are the same thing, and %2f is %2F.
fn plain(path: &str) -> String {
    let b = path.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| path.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(c) if c.is_ascii_alphanumeric() || b"-._~".contains(&c) => {
                out.push(c);
                i += 3;
            }
            Some(c) => {
                out.extend(format!("%{c:02X}").bytes());
                i += 3;
            }
            None if b[i] >= 0x80 => {
                out.extend(format!("%{:02X}", b[i]).bytes());
                i += 1;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `*` is anything, `$` at the end is the end.
fn fits(rule: &str, path: &str) -> bool {
    let (rule, to_the_end) = rule.strip_suffix('$').map_or((rule, false), |r| (r, true));
    let mut pieces = rule.split('*');
    let first = pieces.next().unwrap_or("");
    let Some(mut rest) = path.strip_prefix(first) else { return false };
    let mut pieces = pieces.peekable();
    if pieces.peek().is_none() {
        return !to_the_end || rest.is_empty();
    }
    while let Some(p) = pieces.next() {
        if pieces.peek().is_none() && to_the_end {
            return rest.ends_with(p);
        }
        match rest.find(p) {
            Some(at) => rest = &rest[at + p.len()..],
            None => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_rule_decides() {
        let r = Robots::parse("User-agent: *\nDisallow: /a\nAllow: /a/b\nDisallow: /*.php$\nDisallow: /x*y\nCrawl-delay: 2.5\nSitemap: https://a.b/map.xml", "m5r-search");
        for (path, ok) in [("/", true), ("/a", false), ("/abc", false), ("/a/b/c", true), ("/i.php", false), ("/i.php?x", true), ("/x/1/y/2", false), ("/x", true)] {
            assert_eq!(r.allows(path), ok, "{path}");
        }
        assert_eq!((r.delay, r.sitemaps.as_slice()), (Some(2.5), ["https://a.b/map.xml".to_string()].as_slice()));
    }

    #[test]
    fn our_own_group_comes_first() {
        let text = "User-agent: other\nUser-agent: M5R-Search/1.0\nDisallow: /secret\n\nUser-agent: *\nDisallow: /";
        let r = Robots::parse(text, "m5r-search");
        assert!(r.allows("/a") && !r.allows("/secret/a"));
        assert!(!Robots::parse(text, "somebody").allows("/a"));
    }

    #[test]
    fn odd_files() {
        assert!(Robots::parse("", "b").allows("/x") && Robots::parse("User-agent: *\nDisallow:", "b").allows("/x"));
        assert!(Robots::parse("<html>nope</html>", "b").allows("/x"));
        let r = Robots::parse("User-agent: *\nDisallow: /caf%c3%a9\nDisallow: /%7Ejo", "b");
        assert!(!r.allows("/café") && !r.allows("/caf%C3%A9/x") && !r.allows("/~jo"));
    }
}
