# m5r-search

A search engine with its own eyes.

![The front page](docs/home.webp)

Most small search engines ask a big one and put their name on the answer. This one goes and looks.
It has its own crawler, its own index, its own ranking and its own opinion, in one program of its own.
You give it a list of sites you care about, and it reads them, and the ones they point to, and the ones after that.

| | |
|---|---|
| ![Results, and the knobs that decide their order](docs/results.webp) | ![The crawler at work](docs/crawl.webp) |
| ![Pictures](docs/pictures.webp) | ![Something to read](docs/read.webp) |
| ![A sum](docs/answer.webp) | ![Pages with stickers on them](docs/stuck.webp) |

## What it does

- **The page is the box.** You type on it, as big as it goes, and every question has its own colour.
- **Knobs.** Age, fame and words: three things that decide the order, in the open. Turn one and the results walk to their new places.
- **Everything, pictures, fresh.** Pictures come through the server, so the sites they are from do not learn who looked.
- **Typing like people do.** `raspbery pi` finds raspberry pi, `nodejs` finds Node.js, `baking` finds what was baked.
- **Typing like a machine.** `"these words together"`, `-without`, `site:`, `-site:`, `title:`, `url:`, `lang:`, `after:2026-01`, `before:`, `this OR that`.
- **Answers without looking.** `17*23+4`, `5 ft 3 in to cm`, `time in tokyo`, `days until 24 december`, `0xff to decimal`, `#ff7420`, `timer 5 min`, `roll 2d6`, `flip a coin`, `password 20`. Worked out in the browser. Nobody else hears about it.
- **Somewhere.** A dial that takes you to a page you were not looking for.
- **Read it here.** The words of a page and nothing else, with the trackers left outside. It can read them to you.
- **Stickers.** Smack one on a result and it is kept.
- **More, less, never.** Say it about any site, and your results listen.
- **Somebody else.** `!w bread`, `!gh`, `!map`, `!mdn`, and links to others under every search. Nobody has everything.
- **Out there.** Watch the crawler visit, live. Every site has a face.
- **Nobody watching.** No accounts, no cookies, no log of who looked for what. Settings and stickers stay in the browser.
- **The rest.** Suggestions, the address bar of your browser, `/`, `j` and `k`, light and dark, a calm mode, a home screen app, and `/lite` for when there is no JavaScript.

## Put it on a server

You need a machine with Docker, and [Caddy installed on it](https://caddyserver.com/docs/install) the normal way.
Docker never pulls Caddy: the compose file has only the search engine in it, and it listens on `127.0.0.1` alone.

```sh
git clone https://github.com/wypiek/m5r-search && cd m5r-search
cp .env.example .env
```

Open `.env` and set `SITE`, the address people will type, and `ADMIN_KEY` (try `openssl rand -hex 24`).
Look through [`seeds/sites.txt`](seeds/sites.txt) and make it yours. Point the address at your server, open ports 80 and 443, and then:

```sh
docker compose up -d --build                # the engine, on 127.0.0.1:8038
sudo caddy run --envfile .env               # the outside world, with a certificate
```

That second line is for trying it out, and stops when you close it (if it says the port is taken, Caddy already runs as a service:
do this instead). To keep Caddy running as the service that came with its package:

```sh
sudo cp Caddyfile /etc/caddy/Caddyfile
sudo sed -i 's/{$SITE:localhost}/search.example.com/' /etc/caddy/Caddyfile     # your address
sudo systemctl reload caddy
```

Already have a Caddyfile? All it needs is `reverse_proxy 127.0.0.1:8038`.

It knows nothing on the first day. The first pages are there within a minute, and it is good company after a night.
Open `/crawl` to watch.

### Looking after it

| | |
|---|---|
| Send it somewhere | Add a line to `seeds/sites.txt`, it is read again within a minute. Or enter your `ADMIN_KEY` in the settings of the site, and do it from the page *Out there*. |
| Keep it away from somewhere | `-example.com` or `-*.example.com` in `seeds/sites.txt`. What it knew from there is forgotten. |
| Only the sites on the list | `HOPS=0` in `.env`, then `docker compose up -d` |
| Look from the command line | `docker compose exec search m5r-search search rye bread` |
| Start with a lot at once | `docker compose stop`, then `docker compose run --rm -v ./pages.warc.gz:/in.warc.gz:ro search m5r-search import /in.warc.gz`, then `docker compose up -d`. It takes WARC files, such as the ones of [Common Crawl](https://commoncrawl.org), and JSON lines with `url`, `title` and `text` or `html`. |
| Update | `git pull && docker compose up -d --build` |
| Back up | The volume `m5r-search_index` is all there is |

Everything else that can be set is in [`.env.example`](.env.example) and [`compose.yaml`](compose.yaml).

### If you run a crawler, people will notice

It asks for `robots.txt` first and does what it says, visits a site one page at a time with a second in between or longer,
backs off when a server is tired, and says who it is and where to read about it (the page `/bot` on your site).
It never goes to private addresses, so nobody can use it to look around inside your network.
Please do not make it ruder than that.

## How it finds things

```
seeds ─▶ crawler ─▶ reader ─▶ segments on disk ─▶ two rounds of ranking ─▶ you
           ▲          │
           └─ links ──┘
```

- **The crawler** keeps a line for every site, sorted by how promising a page looks. It reads sitemaps and feeds, and comes back sooner to pages that change and later to ones that never do.
- **The reader** finds the part of a page that is the page, without menus and banners, and how many trackers were on it.
- **The index** is made of files that never change once written, looked at where they lie on the disk. Small ones are put together into bigger ones in the background. Every word knows in which pages it is, where in them, and whether in the title, a heading, the text, the address or what others call the page.
- **The first round** gives every page a score by how rare the words are, where they are, and how much the web thinks of the page (PageRank, over sites and over pages).
- **The second round** looks closely at the best few hundred: whether the words are next to each other and in the right order, how fresh and how readable the page is, what the knobs say, and that one site does not take all the places.

No search library, no model and no other search engine is asked. It is under seven thousand lines of Rust in [`engine`](engine).

## Working on it

Rust 1.91 and Node 22, or newer.

```sh
cd engine && cargo run --release          # the engine on :8038
cd web && npm install && npm run dev      # the site on :5173
```

```sh
cargo test                                # in engine
npm test && npm run check                 # in web
```

```
engine/src/
  text.rs       words, in many languages, and their relatives
  page.rs       from HTML to what a page says
  index/        the files: postings, positions, titles, the pages themselves
  search/       questions, the two rounds, typos, suggestions, the two lines under a result
  crawl/        robots.txt, feeds, addresses, fetching, and who is next
  rank.rs       PageRank
  api.rs        what the site asks, and /lite
web/src/
  pages/        one file for each page
  parts/        what they are made of
  answers.ts    sums, units, clocks, dice
  m5r/          the design, as it comes
```

The look is [m5r-design](https://github.com/wypiek/m5r-design), to build other things with.

## Made with

[Liquid Glass](https://github.com/bilalgursen/liquid-glass) by Bilal Gursen and [Analog UI](https://github.com/TechSquidTV/Analog-UI)
by TechSquidTV (both MIT), [Google Sans Flex](https://fonts.google.com/specimen/Google+Sans+Flex) (SIL OFL) and [Lucide](https://lucide.dev) (ISC).
Their licences are in [`web/src/m5r/licenses`](web/src/m5r/licenses). m5r-search itself is [MIT](LICENSE).
