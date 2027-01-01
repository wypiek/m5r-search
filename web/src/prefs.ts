import { useSyncExternalStore } from 'react'
import { setSounds, type Stuck } from './m5r'

/** A page somebody has put a sticker on. */
export type Kept = { key: string; url: string; site: string; title: string; at: number; stickers: Stuck[] }

export type Prefs = {
  theme: 'auto' | 'light' | 'dark'
  calm: boolean
  sounds: boolean
  safe: boolean
  newTab: boolean
  keyboard: boolean
  /** Empty: whatever the browser speaks. */
  langs: string[]
  more: string[]
  less: string[]
  never: string[]
  remember: boolean
  recent: string[]
  kept: Kept[]
  /** The key of whoever runs this, if that is you. */
  key: string
}
const FIRST: Prefs = { theme: 'auto', calm: false, sounds: true, safe: true, newTab: false, keyboard: true, langs: [], more: [], less: [], never: [], remember: false, recent: [], kept: [], key: '' }

/** All of it stays in this browser. The server is told only what a search needs, and forgets it at once. */
const NAME = 'm5r-search'
const read = (): Prefs => {
  try {
    return { ...FIRST, ...JSON.parse(localStorage.getItem(NAME) ?? '{}') }
  } catch {
    return FIRST
  }
}
let now = read()
const watchers = new Set<() => void>()

const isDark = () => now.theme === 'dark' || (now.theme === 'auto' && matchMedia('(prefers-color-scheme: dark)').matches)
function wear() {
  const dark = isDark()
  document.documentElement.dataset.theme = dark ? 'dark' : 'light'
  if (now.calm) document.documentElement.dataset.motion = 'calm'
  else delete document.documentElement.dataset.motion
  setSounds(now.sounds)
}
wear()
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => (wear(), watchers.forEach((f) => f())))
// Another tab may have changed something.
addEventListener('storage', (e) => e.key === NAME && ((now = read()), wear(), watchers.forEach((f) => f())))

export const prefs = () => now
export function set(change: Partial<Prefs> | ((p: Prefs) => Partial<Prefs>)) {
  now = { ...now, ...(typeof change === 'function' ? change(now) : change) }
  try {
    localStorage.setItem(NAME, JSON.stringify(now))
  } catch {
    // A private window may refuse. It works until it is closed.
  }
  wear()
  watchers.forEach((f) => f())
}
export const usePrefs = () => useSyncExternalStore((f) => (watchers.add(f), () => void watchers.delete(f)), () => now)

export const useDark = () => useSyncExternalStore((f) => (watchers.add(f), () => void watchers.delete(f)), isDark)
export const forgetAll = () => set(FIRST)

export type Taste = 'more' | 'less' | 'never'
export const tasteOf = (p: Prefs, site: string): Taste | null => (['more', 'less', 'never'] as const).find((t) => p[t].includes(site)) ?? null
export const taste = (site: string, to: Taste | null) => set((p) => Object.fromEntries((['more', 'less', 'never'] as const).map((t) => [t, [...p[t].filter((s) => s !== site), ...(t === to ? [site] : [])]])))

export const remember = (q: string) => set((p) => (p.remember ? { recent: [q, ...p.recent.filter((r) => r !== q)].slice(0, 30) } : {}))
