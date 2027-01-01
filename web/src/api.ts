import { useEffect, useState } from 'react'
import { prefs } from './prefs'

export type Piece = { text: string; hit?: boolean }
export type PictureOf = { key: string; n: number; wide: number; high: number; alt: string }
export type Hit = {
  key: string; url: string; site: string; site_name: string; title: Piece[]; text: Piece[]; lang: string; published: number; fetched: number
  home: boolean; trackers: number; fame: number; minutes: number; picture: PictureOf | null; missing: string[]; also: { key: string; url: string; title: string }[]
}
export type Seen = PictureOf & { src: string; url: string; site: string; title: string }
export type Found = { query: string; total: number; took: number; page: number; more: boolean; hits: Hit[]; pictures: Seen[]; meant: string | null; instead: string | null; related: string[]; loose: boolean }
export type Suggestion = { text: string; site?: boolean }
export type Kind = 'web' | 'pictures' | 'fresh'
/** -1 to 1 each, the middle is 0. */
export type Knobs = { fresh: number; famous: number; exact: number }
export type Block = { heading: boolean; text: string }
export type Page = {
  key: string; url: string; site: string; siteName: string; title: string; description: string; blocks: Block[]; noCopy: boolean; pictures: PictureOf[]
  trackers: number; published: number; fetched: number; words: number; fame: number; lang: string
}
export type Small = { key: string; url: string; title: string; published: number; fetched: number; fame: number; picture: PictureOf | null }
export type Site = {
  site: string; title: string | null; description: string | null; pages: number; words: number; fame: number; langs: string[]; trackers: number; top: Small[]; new: Small[]; friends: string[]
  crawl: { heard: number; delay: number; next: number; robots_at: number; hops: number } | null; closed: boolean
}
export type Stats = {
  pages: number; sites: number; heard: number; words: number; bytes: number; most: number; crawling: boolean; on: boolean; outNow: number; workers: number; fetched: number; traffic: number
  minutes: number[]; since: number; admin: boolean; agent: string; bot: string; delay: number; version: string; biggest: { site: string; title: string; pages: number; weight: number }[]
}
export type Visit = { what: 'new' | 'changed' | 'same' | 'gone' | 'moved' | 'refused' | 'failed' | 'waiting' | 'left out' | 'list'; site: string; url: string; title: string; at: number }
export type Somewhere = { key: string; url: string; site: string; title: string; description: string; picture: PictureOf | null }

async function ask<T>(path: string, init?: RequestInit): Promise<T> {
  let answer: Response
  try {
    answer = await fetch(path, init)
  } catch (e) {
    if ((e as Error).name === 'AbortError') throw e
    throw new Error('We cannot reach the engine. Are you online?')
  }
  const body = await answer.json().catch(() => null)
  if (!answer.ok) throw new Error(body?.error ?? 'Something broke. It was not you.')
  return body
}

const common = () => {
  const p = prefs()
  const all = new URLSearchParams()
  if (!p.safe) all.set('safe', '0')
  if (p.langs.length) all.set('langs', p.langs.join(','))
  for (const t of ['more', 'less', 'never'] as const) if (p[t].length) all.set(t, p[t].join(','))
  return all
}

export const pictureOf = (p: { key: string; n: number }, w: 160 | 480 | 1200) => `/pic/${p.key}/${p.n}?w=${w}`

/** Searches that were done already, so that going back is at once. */
const done = new Map<string, Found>()
export function search(q: string, { kind, page, knobs, literal }: { kind: Kind; page: number; knobs: Knobs; literal: boolean }, signal?: AbortSignal): Promise<Found> | Found {
  const all = common()
  all.set('q', q)
  if (kind !== 'web') all.set('kind', kind)
  if (page) all.set('page', String(page))
  if (literal) all.set('literal', '1')
  for (const k of ['fresh', 'famous', 'exact'] as const) if (knobs[k]) all.set(k, knobs[k].toFixed(2))
  const path = `/api/search?${all}`
  const have = done.get(path)
  if (have) return have
  return ask<Found>(path, { signal }).then((found) => {
    done.set(path, found)
    if (done.size > 60) done.delete(done.keys().next().value!)
    return found
  })
}
export const suggest = (q: string, signal: AbortSignal) => ask<Suggestion[]>(`/api/suggest?q=${encodeURIComponent(q)}`, { signal })
export const somewhere = () => ask<Somewhere>(`/api/somewhere?${common()}`)
export const admin = <T = unknown>(what: 'begin' | 'block' | 'again' | 'pause' | 'check', body: unknown, key = prefs().key) =>
  ask<T>(`/api/admin/${what}`, { method: 'POST', headers: { 'content-type': 'application/json', authorization: `Bearer ${key}` }, body: JSON.stringify(body) })

const got = new Map<string, unknown>()
/** Something from the engine. Shows what it had last time until there is something newer. `every` asks again after so many milliseconds. */
export function useGet<T>(path: string | null, every?: number): { data: T | undefined; error: string | undefined } {
  const [state, set] = useState<{ path: string | null; data?: T; error?: string }>({ path })
  useEffect(() => {
    if (!path) return
    const stop = new AbortController()
    let timer: ReturnType<typeof setTimeout>
    const load = () =>
      ask<T>(path, { signal: stop.signal })
        .then((data) => (got.set(path, data), set({ path, data })))
        .catch((e: Error) => e.name !== 'AbortError' && set((s) => ({ path, data: s.path === path ? s.data : undefined, error: e.message })))
        .finally(() => every && !stop.signal.aborted && (timer = setTimeout(load, every)))
    void load()
    return () => (stop.abort(), clearTimeout(timer))
  }, [path, every])
  const mine = state.path === path
  return { data: (mine ? state.data : undefined) ?? (path ? (got.get(path) as T) : undefined), error: mine ? state.error : undefined }
}
