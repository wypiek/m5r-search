/** Other places to ask. Nobody has everything, and it is not a secret. */
export const ELSEWHERE = [
  { name: 'Wikipedia', bang: ['w', 'wiki'], url: 'https://en.wikipedia.org/w/index.php?search=' },
  { name: 'DuckDuckGo', bang: ['d', 'ddg'], url: 'https://duckduckgo.com/?q=' },
  { name: 'Marginalia', bang: ['mg'], url: 'https://marginalia-search.com/search?query=' },
  { name: 'Mojeek', bang: ['mj'], url: 'https://www.mojeek.com/search?q=' },
  { name: 'OpenStreetMap', bang: ['map', 'osm'], url: 'https://www.openstreetmap.org/search?query=' },
  { name: 'GitHub', bang: ['gh'], url: 'https://github.com/search?type=repositories&q=' },
  { name: 'MDN', bang: ['mdn'], url: 'https://developer.mozilla.org/en-US/search?q=' },
  { name: 'Archive', bang: ['ia', 'archive'], url: 'https://archive.org/search?query=' },
  { name: 'Google', bang: ['g'], url: 'https://www.google.com/search?q=' },
  { name: 'Bing', bang: ['b'], url: 'https://www.bing.com/search?q=' },
  { name: 'YouTube', bang: ['yt'], url: 'https://www.youtube.com/results?search_query=' },
  { name: 'Hacker News', bang: ['hn'], url: 'https://hn.algolia.com/?q=' },
  { name: 'Stack Overflow', bang: ['so'], url: 'https://stackoverflow.com/search?q=' },
  { name: 'npm', bang: ['npm'], url: 'https://www.npmjs.com/search?q=' },
  { name: 'crates.io', bang: ['crate'], url: 'https://crates.io/search?q=' },
  { name: 'Wiktionary', bang: ['wt'], url: 'https://en.wiktionary.org/w/index.php?search=' },
] as const

/** `!w bread` or `bread !w`: straight to somebody else. */
export function bang(text: string): { name: string; url: string } | null {
  const m = /(?:^|\s)!([a-z]+)(?=\s|$)/i.exec(text)
  const to = m && ELSEWHERE.find((e) => (e.bang as readonly string[]).includes(m[1].toLowerCase()))
  if (!to) return null
  const rest = text.replace(m[0], ' ').trim()
  return rest ? { name: to.name, url: to.url + encodeURIComponent(rest) } : { name: to.name, url: new URL(to.url).origin }
}
