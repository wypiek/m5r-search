use super::*;
use crate::page::{Block, Page};

fn page(url: &str, title: &str, text: &str) -> Page {
    let blocks = text.split('\n').map(|t| Block { heading: t.starts_with('#'), text: t.trim_start_matches(['#', ' ']).into() }).collect();
    Page { url: url.into(), title: title.into(), blocks, lang: "en".into(), fetched: 1, ..Default::default() }.settle()
}

struct Web(Arc<Search>, #[allow(dead_code)] tempfile::TempDir);

fn web(pages: Vec<Page>) -> Web {
    let dir = tempfile::tempdir().unwrap();
    let index = Index::open(dir.path()).unwrap();
    // In three goes, so that there is more than one segment.
    let third = pages.len().div_ceil(3);
    for some in pages.chunks(third.max(1)) {
        some.iter().for_each(|p| index.put(p.clone()));
        index.flush();
    }
    let s = Search::new(index);
    s.learner.learn(&s.index);
    Web(s, dir)
}

impl Web {
    fn ask(&self, text: &str) -> Arc<Answer> {
        self.with(text, |_| {})
    }
    fn with(&self, text: &str, f: impl FnOnce(&mut Ask)) -> Arc<Answer> {
        let mut ask = Ask { text: text.into(), per_page: 10, langs: vec!["en".into()], safe: true, ..Default::default() };
        f(&mut ask);
        self.0.ask(&ask)
    }
    fn urls(&self, text: &str) -> Vec<String> {
        self.ask(text).hits.iter().map(|h| h.url.clone()).collect()
    }
}

const LONG: &str = "There is a lot to say about this and most of it has been said before by people who had more time for it than we do today.";

fn bakery() -> Web {
    let mut all = vec![
        page("https://bread.example/", "The Bread Site", &format!("Everything about bread.\n{LONG}")),
        page("https://bread.example/sourdough", "Sourdough for beginners | The Bread Site", &format!("# Sourdough\nFeed the starter with rye flour. Bake it hot.\n{LONG}")),
        page("https://bread.example/rye", "Rye bread | The Bread Site", &format!("Rye bread is dark bread. Sourdough helps.\n{LONG}")),
        page("https://news.example/2026/01/02/bread", "Bread gets dearer", &format!("Flour costs more.\n{LONG}")),
        page("https://cats.example/", "Cats", &format!("Cats sleep on bread sometimes. The cat is baking in the sun.\n{LONG}")),
        page("https://code.example/node", "Learn Node.js", &format!("Node.js runs JavaScript. C++ does not.\n{LONG}")),
        page("https://jp.example/", "東京の猫", "東京には猫がたくさんいます。京東は会社です。"),
    ];
    for i in 0..40 {
        all.push(page(&format!("https://filler.example/{i}"), &format!("Page number {i}"), &format!("This one is about thing{i} and nothing else. {LONG}")));
    }
    web(all)
}

#[test]
fn the_right_page_is_on_top() {
    let w = bakery();
    assert_eq!(w.urls("sourdough")[0], "https://bread.example/sourdough");
    assert_eq!(w.urls("rye bread")[0], "https://bread.example/rye");
    assert_eq!(w.urls("bread site")[0], "https://bread.example/");
    assert_eq!(w.urls("the cats")[0], "https://cats.example/");
}

#[test]
fn nobody_else_knows() {
    let w = web((0..15).map(|i| page(&format!("https://quakes.example/{i}"), &format!("Volcano {i}"), &format!("Number{i} volcano{i} lava{i} smoke{i}. A volcano is hot."))).collect());
    let (first, second) = (w.with("volcano", |_| {}), w.with("volcano", |a| a.page = 1));
    assert_eq!((first.hits.len(), first.more, second.hits.len(), second.more), (10, true, 5, false));
    assert!(first.hits.iter().all(|h| h.also.is_empty()));
    let all: std::collections::HashSet<_> = first.hits.iter().chain(&second.hits).map(|h| &h.url).collect();
    assert_eq!(all.len(), 15);
}

#[test]
fn called_just_that() {
    let w = web(vec![
        page("https://forum.example/t/1", "Steam does not start since the update of steam", &format!("Steam, steam, steam. {LONG}")),
        page("https://wiki.example/steam", "The Wiki - Steam", &format!("A shop for games. {LONG}")),
        page("https://wiki.example/other", "The Wiki - Other things", &format!("No steam in here. {LONG}")),
    ]);
    assert_eq!(w.urls("steam")[0], "https://wiki.example/steam");
}

#[test]
fn words_have_relatives_unless_somebody_insists() {
    let w = bakery();
    assert!(w.urls("baked").contains(&"https://bread.example/sourdough".into()));
    assert!(w.with("baked", |a| a.knobs.exact = 1.0).hits.is_empty());
    assert!(w.urls("\"baked\"").is_empty());
}

#[test]
fn node_js_by_any_name() {
    let w = bakery();
    for q in ["node.js", "nodejs", "node js", "Node.JS"] {
        assert_eq!(w.urls(q)[0], "https://code.example/node", "{q}");
    }
    assert_eq!(w.urls("c++"), ["https://code.example/node"]);
}

#[test]
fn quotes_and_minus_and_places() {
    let w = bakery();
    assert_eq!(w.urls("\"dark bread\""), ["https://bread.example/rye"]);
    assert!(w.urls("\"bread dark\"").is_empty());
    assert!(!w.urls("bread -cats").contains(&"https://cats.example/".into()));
    assert!(!w.urls("bread -\"dark bread\"").contains(&"https://bread.example/rye".into()));
    assert!(w.urls("bread site:bread.example").iter().all(|u| u.starts_with("https://bread.example/")));
    assert!(w.urls("bread -site:bread.example").iter().all(|u| !u.starts_with("https://bread.example/")));
    assert_eq!(w.urls("title:dearer bread"), ["https://news.example/2026/01/02/bread"]);
    assert_eq!(w.urls("url:rye bread"), ["https://bread.example/rye"]);
    assert_eq!(w.ask("site:bread.example").total, 3);
}

#[test]
fn scripts_without_spaces() {
    let w = bakery();
    assert_eq!(w.urls("東京"), ["https://jp.example/"]);
    assert!(w.urls("京都").is_empty());
}

#[test]
fn a_typo_does_not_end_it() {
    let w = bakery();
    let a = w.ask("sourdoguh");
    assert_eq!((a.instead.as_deref(), a.hits[0].url.as_str()), (Some("sourdough"), "https://bread.example/sourdough"));
    assert!(w.with("sourdoguh", |a| a.literal = true).hits.is_empty());
}

#[test]
fn most_of_it_when_nothing_has_all_of_it() {
    let w = bakery();
    let a = w.ask("sourdough starter jellyfish");
    assert!(a.loose);
    assert_eq!(a.hits[0].url, "https://bread.example/sourdough");
    assert_eq!(a.hits[0].missing, ["jellyfish"]);
}

#[test]
fn a_page_that_changed_is_there_once() {
    let w = bakery();
    let index = &w.0.index;
    let before = index.len();
    index.put(page("https://bread.example/rye", "Rye, revisited", &format!("Everything changed about pumpernickel. {LONG}")));
    index.flush();
    assert_eq!(index.len(), before);
    assert_eq!(w.urls("pumpernickel"), ["https://bread.example/rye"]);
    assert!(w.urls("\"dark bread\"").is_empty());
    index.merge(index.view().to_vec()).unwrap();
    assert_eq!((index.view().len(), index.len()), (1, before));
    assert_eq!(w.urls("pumpernickel"), ["https://bread.example/rye"]);
    assert!(w.urls("\"dark bread\"").is_empty());
    let key = crate::crawl::address::key(&url::Url::parse("https://bread.example/rye").unwrap());
    assert_eq!(index.find(key).unwrap().0.stored(index.find(key).unwrap().1).unwrap().title, "Rye, revisited");
    index.remove(vec![key]);
    index.flush();
    assert!(w.urls("pumpernickel").is_empty() && index.len() == before - 1);
}

#[test]
fn it_is_all_still_there_tomorrow() {
    let Web(s, dir) = bakery();
    let (n, keys) = (s.index.len(), s.ask(&Ask { text: "bread".into(), per_page: 10, ..Default::default() }).hits.len());
    s.index.remove(vec![s.index.view()[0].facts(0).key]);
    s.index.flush();
    drop(s);
    let index = Index::open(dir.path()).unwrap();
    assert_eq!(index.len(), n - 1);
    let s = Search::new(index);
    s.learner.learn(&s.index);
    assert!(s.ask(&Ask { text: "bread".into(), per_page: 10, ..Default::default() }).hits.len() + 1 >= keys);
}

#[test]
fn knobs_do_something() {
    let mut old = page("https://old.example/bread", "Bread then", &format!("Bread in the old days. {LONG}"));
    old.published = 1_000_000_000;
    let mut new = page("https://new.example/bread", "Bread now", &format!("Bread in our days. {LONG}"));
    new.published = crate::now() - 86_400;
    let (old_key, new_key) = (old.key, new.key);
    let w = web(vec![old, new]);
    let first = |k: Knobs| w.with("bread", |a| a.knobs = k).hits[0].url.clone();
    assert!(first(Knobs { age: 1.0, ..Default::default() }).contains("new"));
    assert!(first(Knobs { age: -1.0, ..Default::default() }).contains("old"));
    w.0.index.set_weights([(old_key, 250), (new_key, 5)].into());
    assert!(first(Knobs { fame: 1.0, ..Default::default() }).contains("old"));
    assert!(first(Knobs { fame: -1.0, ..Default::default() }).contains("new"));
    let hits = w.with("bread", |a| a.never = vec!["old.example".into()]);
    assert_eq!(hits.hits.len(), 1);
}

#[test]
fn suggestions() {
    let w = bakery();
    let s = |t: &str| w.0.suggest(t, 6).into_iter().map(|s| s.text).collect::<Vec<_>>();
    assert!(s("sourd").contains(&"Sourdough for beginners".into()));
    assert!(s("rye fl").contains(&"rye flour".into()));
    assert_eq!(s("bread.ex")[0], "bread.example");
    assert!(s("").is_empty() && s("qqqq").is_empty());
}
