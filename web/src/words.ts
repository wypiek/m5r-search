import { TONES, type ToneName } from './m5r'

const SMALL = new Set('a an and are as at be by for from how i in is it my of on or that the this to was what when where who why will with you your do does can best der die das und le la les el los de'.split(' '))

/** Every question has its colour, and always the same one. It comes from how its first real word begins, so it has settled before somebody is done typing. */
export function toneFor(text: string): ToneName {
  const words = text.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean)
  const word = (words.find((w) => !SMALL.has(w)) ?? '').slice(0, 3)
  if (!word) return 'lemon'
  let n = 2166136261
  for (const c of word) n = Math.imul(n ^ c.codePointAt(0)!, 16777619)
  n = Math.imul(n ^ (n >>> 15), 2246822507)
  return TONES[(n >>> 0) % TONES.length]
}

const DAY = 86_400
export function ago(seconds: number, now = Date.now() / 1000) {
  const s = Math.max(0, now - seconds)
  if (s < 60) return 'just now'
  if (s < 3600) return `${Math.floor(s / 60)} min ago`
  if (s < DAY) return `${Math.floor(s / 3600)} h ago`
  if (s < 2 * DAY) return 'yesterday'
  if (s < 7 * DAY) return `${Math.floor(s / DAY)} days ago`
  return date(seconds)
}
export const date = (seconds: number) => new Date(seconds * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' })

/** Where to put each find that has a day on it. */
export function dayOf(seconds: number, now = Date.now() / 1000) {
  const days = Math.floor(now / DAY) - Math.floor(seconds / DAY)
  if (days <= 0) return 'Today'
  if (days === 1) return 'Yesterday'
  if (days < 7) return 'This week'
  if (days < 31) return 'This month'
  const d = new Date(seconds * 1000)
  return d.getFullYear() === new Date(now * 1000).getFullYear() ? 'This year' : String(d.getFullYear())
}
export const count = (n: number) => n.toLocaleString('en')
export const some = (n: number, one: string, many = `${one}s`) => `${count(n)} ${n === 1 ? one : many}`
export const bytes = (n: number) => {
  const step = n < 1e6 ? 0 : n < 1e9 ? 1 : 2
  const value = n / [1e3, 1e6, 1e9][step]
  return `${value >= 100 ? Math.round(value) : value.toFixed(1)} ${['kB', 'MB', 'GB'][step]}`
}
/** A long number gets smaller digits, so that there is room beside it on a display. */
export const digits = (value: string) => (value.length > 7 ? 'text-[25px] tracking-[0.03em] max-[359px]:text-[17px] max-[359px]:tracking-normal' : value.length > 5 ? 'text-[31px] tracking-[0.06em] max-[359px]:text-[20px] max-[359px]:tracking-normal' : value.length > 4 ? 'tracking-[0.08em]' : undefined)
/** example.com › bread › rye */
export function trail(url: string) {
  try {
    const u = new URL(url)
    const parts = u.pathname.split('/').filter(Boolean).map((p) => { try { return decodeURIComponent(p) } catch { return p } })
    return parts.length > 3 ? [parts[0], '…', parts.at(-1)!] : parts
  } catch {
    return []
  }
}
