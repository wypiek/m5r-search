/** How things move here. Springs, never curves with a fixed time, so a second push is answered from where things are. */
export const spring = {
  /** Something being carried from one place to another. */
  fly: { type: 'spring', stiffness: 330, damping: 31, mass: 0.9 },
  /** A digit, a page: heavy, with one small overshoot. */
  roll: { type: 'spring', stiffness: 260, damping: 24, mass: 0.9 },
  /** A message, a menu: there at once. */
  pop: { type: 'spring', stiffness: 520, damping: 27 },
  /** A sticker, a face: cannot help wobbling. */
  jelly: { type: 'spring', stiffness: 520, damping: 12 },
} as const
