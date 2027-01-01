/** The colours live in theme.css. These are their names, in the order that makes neighbours clash a little. */
export const TONES = ['cobalt', 'tangerine', 'mint', 'raspberry', 'lemon', 'teal', 'bubblegum', 'pitch', 'lilac', 'tomato', 'sky', 'cocoa'] as const
export type ToneName = (typeof TONES)[number]
export type Tone = { name: ToneName; bg: string; num: string; ink: string }

const made = new Map<string, Tone>()
/** A colour as CSS, ready for a style: `tone('lemon').bg` is `var(--lemon)`. */
export function tone(name: ToneName | (string & {})): Tone {
  const known = (TONES as readonly string[]).includes(name) ? (name as ToneName) : TONES[0]
  const have = made.get(known) ?? { name: known, bg: `var(--${known})`, num: `var(--${known}-num)`, ink: `var(--${known}-ink)` }
  made.set(known, have)
  return have
}
/** The colour for the nth of anything: days, rooms, people. Goes round for ever, in both directions. */
export const nth = (n: number): ToneName => TONES[((Math.floor(n) % TONES.length) + TONES.length) % TONES.length]
/** Something in the room's own colour would melt into it, so it turns its colours round. */
export const standOut = (name: ToneName, room?: ToneName): Tone => (name === room ? { ...tone(name), bg: tone(name).num, num: tone(name).bg, ink: '#0c0c0e' } : tone(name))
