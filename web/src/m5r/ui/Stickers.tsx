import { animate, motion, useMotionValue, useSpring, useTransform, useVelocity } from 'motion/react'
import { type PointerEvent as ReactPointerEvent, type ReactNode, useEffect, useLayoutEffect, useRef, useSyncExternalStore } from 'react'
import { createPortal } from 'react-dom'
import { cn } from '../cn'
import { buzz, sound } from '../sound'
import { STICKERS, StickerArt, type StickerId, stickerName } from './StickerArt'

/** One that has been stuck down. `x` and `y` go from 0 to 1 across whatever it is on, so it keeps its place at any size. */
export type Stuck = { id: string; sticker: StickerId; x: number; y: number; turn: number }

/** The sticker in the air: lifted off the sheet and following a finger. */
type Held = { sticker: StickerId; x: number; y: number; over: HTMLElement | null } | null
let held: Held = null
const tell = new Set<() => void>()
const hold = (next: Held) => {
  held = next
  tell.forEach((f) => f())
}
const useHeld = <T,>(pick: (held: Held) => T) => useSyncExternalStore((f) => (tell.add(f), () => void tell.delete(f)), () => pick(held), () => pick(null))

const surfaces = new Map<Element, (stuck: Stuck) => void>()
/** Only just landed here: these get the smack, the rest lie still. */
const fresh = new Set<string>()
const within = (n: number) => Math.min(1, Math.max(0, n))
const surfaceAt = (x: number, y: number) => document.elementsFromPoint(x, y).map((e) => e.closest<HTMLElement>('[data-sticky]')).find(Boolean) ?? null

/** A sticker to hand to your own state, with a fresh id and a crooked angle. Counts as having just landed. */
export function newStuck(sticker: StickerId, x = 0.2 + Math.random() * 0.6, y = 0.2 + Math.random() * 0.6): Stuck {
  const stuck = { id: Math.random().toString(36).slice(2), sticker, x: within(x), y: within(y), turn: Math.round(Math.random() * 30 - 15) }
  fresh.add(stuck.id)
  sound.smack()
  buzz(14)
  return stuck
}

/** Something stickers stick to. Keep the list yourself: `onStick` hands you each new one. */
export function Sticky({ stickers, onStick, onPeel, size = 84, className, children }: { stickers: Stuck[]; onStick?: (stuck: Stuck) => void; /** Makes them buttons that peel off. */ onPeel?: (id: string) => void; size?: number; className?: string; children?: ReactNode }) {
  const box = useRef<HTMLDivElement>(null)
  const over = useHeld((h) => Boolean(h && h.over === box.current))
  const take = useRef(onStick)
  useLayoutEffect(() => void (take.current = onStick))
  const open = Boolean(onStick)
  useEffect(() => {
    const el = box.current!
    if (!open) return
    surfaces.set(el, (stuck) => take.current?.(stuck))
    return () => void surfaces.delete(el)
  }, [open])
  return (
    <div ref={box} data-sticky={open ? '' : undefined} className={cn('relative transition-transform duration-300 ease-pop', over && 'scale-[1.03]', className)}>
      {children}
      <div className="pointer-events-none absolute inset-0">
        {stickers.map((s) => {
          const art = <StickerArt id={s.sticker} size={size} />
          return (
            <motion.span
              key={s.id}
              className="absolute"
              style={{ left: `${s.x * 100}%`, top: `${s.y * 100}%`, x: '-50%', y: '-50%' }}
              initial={fresh.has(s.id) ? { scale: 1.9, rotate: s.turn + 14, opacity: 0.6 } : { scale: 0, rotate: s.turn - 30 }}
              animate={{ scale: 1, rotate: s.turn, opacity: 1 }}
              transition={{ type: 'spring', stiffness: 620, damping: 19 }}
            >
              {onPeel ? <button type="button" aria-label={`Peel off the ${stickerName(s.sticker)} sticker`} className="pointer-events-auto block transition-transform duration-200 ease-pop hover:scale-110 hover:-rotate-6" onClick={(e) => (e.stopPropagation(), sound.pop(), onPeel(s.id))}>{art}</button> : art}
            </motion.span>
          )
        })}
      </div>
    </div>
  )
}

/** It swings behind the pointer, and flies home if let go over nothing. */
function InHand({ size }: { size: number }) {
  const now = useHeld((h) => h)
  const x = useMotionValue(now?.x ?? 0)
  const y = useMotionValue(now?.y ?? 0)
  const lean = useSpring(useTransform(useVelocity(x), [-1400, 1400], [-26, 26]), { stiffness: 260, damping: 16 })
  useEffect(() => {
    if (!now) return
    x.set(now.x)
    y.set(now.y)
  }, [now, x, y])
  if (!now) return null
  return createPortal(
    <motion.div className="pointer-events-none fixed top-0 left-0 z-[90]" style={{ x, y, rotate: lean }}>
      <motion.div initial={{ scale: 0.7 }} animate={{ scale: now.over ? 1.06 : 1.28 }} transition={{ type: 'spring', stiffness: 500, damping: 20 }} className="-translate-x-1/2 -translate-y-1/2">
        <StickerArt id={now.sticker} size={size} />
      </motion.div>
    </motion.div>,
    document.body,
  )
}

/**
 * The sheet to take them from. Drag one onto any `Sticky` on the page. A press without a drag calls `onTap`, which is also
 * what the keyboard does, so give it somewhere sensible to go.
 */
export function StickerSheet({ stickers = STICKERS, onTap, size = 58, className }: { stickers?: readonly StickerId[]; onTap?: (id: StickerId) => void; size?: number; className?: string }) {
  const start = useRef<{ id: StickerId; x: number; y: number; moved: boolean } | null>(null)
  const dragged = useRef(false)
  const inHand = useHeld((h) => h?.sticker)
  const down = (id: StickerId) => (e: ReactPointerEvent<HTMLButtonElement>) => {
    if (e.button !== 0) return
    start.current = { id, x: e.clientX, y: e.clientY, moved: false }
    dragged.current = false
    e.currentTarget.setPointerCapture(e.pointerId)
  }
  const move = (e: ReactPointerEvent) => {
    const s = start.current
    if (!s) return
    if (!s.moved && Math.hypot(e.clientX - s.x, e.clientY - s.y) < 7) return
    if (!s.moved) sound.pop()
    s.moved = dragged.current = true
    hold({ sticker: s.id, x: e.clientX, y: e.clientY, over: surfaceAt(e.clientX, e.clientY) })
  }
  const up = (e: ReactPointerEvent<HTMLButtonElement>) => {
    const s = start.current
    start.current = null
    if (!s?.moved) return
    const on = e.type === 'pointerup' ? surfaceAt(e.clientX, e.clientY) : null
    if (on) {
      const r = on.getBoundingClientRect()
      hold(null)
      return surfaces.get(on)?.(newStuck(s.id, (e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height))
    }
    // Nothing there: back to the sheet.
    const r = e.currentTarget.getBoundingClientRect()
    const to = { x: r.left + r.width / 2, y: r.top + r.height / 2 }
    const from = { x: e.clientX, y: e.clientY }
    animate(0, 1, { type: 'spring', stiffness: 320, damping: 30, onUpdate: (t) => hold({ sticker: s.id, x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t, over: null }), onComplete: () => hold(null) })
  }
  return (
    <>
      <div className={cn('flex flex-wrap gap-2.5', className)}>
        {stickers.map((id) => (
          <button
            key={id}
            type="button"
            aria-label={`${stickerName(id)} sticker`}
            className={cn('shrink-0 cursor-grab touch-pan-x rounded-2xl transition-[transform,opacity] duration-200 ease-pop hover:-translate-y-1 hover:scale-110 hover:-rotate-6 active:cursor-grabbing', inHand === id && 'opacity-25')}
            onPointerDown={down(id)}
            onPointerMove={move}
            onPointerUp={up}
            onPointerCancel={up}
            onDragStart={(e) => e.preventDefault()}
            // A drag ends in a click as well. One without a pointer (`detail` is 0) is the keyboard.
            onClick={(e) => (e.detail === 0 || !dragged.current) && onTap?.(id)}
          >
            <StickerArt id={id} size={size} />
          </button>
        ))}
      </div>
      <InHand size={Math.max(72, size * 1.5)} />
    </>
  )
}
