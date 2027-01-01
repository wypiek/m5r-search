import { type ToneName, TONES } from './tones'

export const SHAPES = ['circle', 'squircle', 'flower', 'pebble', 'clover', 'egg', 'cookie', 'cloud', 'gem', 'bread'] as const
export const EYES = ['dots', 'tall', 'wide', 'sleepy', 'happy', 'wink', 'side', 'shades', 'specs', 'lashes', 'cyclops', 'sparkle'] as const
export const MOUTHS = ['smile', 'grin', 'flat', 'oh', 'tongue', 'smirk', 'cat', 'teeth', 'wobble', 'none'] as const
export const HATS = ['none', 'sprout', 'beanie', 'bow', 'cap', 'antenna', 'party', 'headphones', 'halo', 'horns'] as const

export type FaceSpec = {
  /** One of the twelve colours. */
  color: ToneName | (string & {})
  shape: (typeof SHAPES)[number]
  eyes: (typeof EYES)[number]
  mouth: (typeof MOUTHS)[number]
  hat: (typeof HATS)[number]
}

const pick = <T,>(list: readonly T[]) => list[Math.floor(Math.random() * list.length)]
/** Nobody in particular. Half of them come without a hat. */
export const randomFace = (): FaceSpec => ({ color: pick(TONES), shape: pick(SHAPES), eyes: pick(EYES), mouth: pick(MOUTHS.slice(0, -1)), hat: Math.random() < 0.55 ? 'none' : pick(HATS.slice(1)) })
/** The same face for the same name, every time: for people who have not made one. */
export function faceFor(name: string): FaceSpec {
  let n = 2166136261
  for (const c of name) n = Math.imul(n ^ c.codePointAt(0)!, 16777619)
  const next = <T,>(list: readonly T[]) => {
    n = Math.imul(n ^ (n >>> 15), 2246822507)
    return list[(n >>> 0) % list.length]
  }
  return { color: next(TONES), shape: next(SHAPES), eyes: next(EYES), mouth: next(MOUTHS.slice(0, -1)), hat: next([...HATS, 'none', 'none', 'none', 'none'] as const) }
}
