import { ArrowLeft, ArrowRight, X } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { useEffect, useState } from 'react'
import { createPortal } from 'react-dom'
import { pictureOf, type Seen } from '../api'
import { go } from '../go'
import { Face, faceFor, Room, sound, spring, type ToneName } from '../m5r'
import { GlassButton } from '../m5r/glass'

const shapeOf = (p: Seen) => Math.min(2.4, Math.max(0.6, p.wide && p.high ? p.wide / p.high : 1.35))

/** Pictures in rows that fill the page, each as wide as its shape wants. */
export function Pictures({ all }: { all: Seen[] }) {
  const [gone, setGone] = useState<string[]>([])
  const [shapes, setShapes] = useState<Record<string, number>>({})
  const [open, setOpen] = useState<number | null>(null)
  const shown = all.filter((p) => !gone.includes(p.src))
  return (
    <>
      <ul className="flex flex-wrap gap-3 after:flex-[999_1_0] after:content-['']">
        {shown.map((p, i) => {
          const shape = shapes[p.src] ?? shapeOf(p)
          return (
            <li key={p.src} className="group relative" style={{ flex: `${shape} 1 ${shape * (innerWidth < 640 ? 130 : 210)}px` }}>
              <button type="button" aria-label={`${p.alt}, from ${p.site}`} onClick={() => (sound.pop(), setOpen(i))} className="block w-full overflow-hidden rounded-[26px] bg-soft">
                <motion.img
                  layoutId={`picture-${p.src}`}
                  src={pictureOf(p, 480)}
                  alt=""
                  loading={i < 12 ? 'eager' : 'lazy'}
                  className="w-full object-cover transition-[filter] duration-300"
                  style={{ aspectRatio: shape, borderRadius: 26 }}
                  transition={spring.fly}
                  onLoad={(e) => {
                    const { naturalWidth: w, naturalHeight: h } = e.currentTarget
                    if (w && h) setShapes((s) => ({ ...s, [p.src]: Math.min(2.4, Math.max(0.6, w / h)) }))
                  }}
                  onError={() => setGone((g) => [...g, p.src])}
                />
              </button>
              <span className="pointer-events-none absolute -bottom-2 -left-1 transition-transform duration-300 ease-pop group-hover:-translate-y-2 group-hover:-rotate-6"><Face face={faceFor(p.site)} size={40} /></span>
            </li>
          )
        })}
      </ul>
      {createPortal(<AnimatePresence>{open !== null && shown[open] && <Open key="open" all={shown} at={open} onAt={setOpen} shape={shapes[shown[open].src] ?? shapeOf(shown[open])} />}</AnimatePresence>, document.body)}
    </>
  )
}

function Open({ all, at, onAt, shape }: { all: Seen[]; at: number; onAt: (at: number | null) => void; shape: number }) {
  const p = all[at]
  const face = faceFor(p.site)
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onAt(null)
      if (e.key === 'ArrowRight' && at < all.length - 1) onAt(at + 1)
      if (e.key === 'ArrowLeft' && at > 0) onAt(at - 1)
    }
    addEventListener('keydown', key)
    document.documentElement.style.overflow = 'hidden'
    return () => (removeEventListener('keydown', key), void (document.documentElement.style.overflow = ''))
  }, [all, at, onAt])
  return (
    <motion.div role="dialog" aria-modal aria-label={p.alt} className="fixed inset-0 z-50" initial={{ clipPath: 'inset(100% 0 0 0 round 60px)' }} animate={{ clipPath: 'inset(0% 0 0 0 round 0px)' }} exit={{ clipPath: 'inset(100% 0 0 0 round 60px)', transition: { duration: 0.22 } }} transition={spring.fly}>
      <Room tone={face.color as ToneName} className="flex h-full flex-col gap-5 p-5 sm:p-8">
        <div className="flex items-center gap-3">
          <p className="say mr-auto text-[15px] tabular-nums">{at + 1} of {all.length}</p>
          <GlassButton size="lg" className="w-12 !px-0" aria-label="The one before" disabled={at === 0} onClick={() => onAt(at - 1)}><ArrowLeft /></GlassButton>
          <GlassButton size="lg" className="w-12 !px-0" aria-label="The next one" disabled={at === all.length - 1} onClick={() => onAt(at + 1)}><ArrowRight /></GlassButton>
          <GlassButton size="lg" className="w-12 !px-0" aria-label="Close" autoFocus onClick={() => onAt(null)}><X /></GlassButton>
        </div>
        <div className="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)_auto] gap-6 lg:grid-cols-[minmax(0,1fr)_360px] lg:grid-rows-1">
          <div className="grid min-h-0 place-items-center" onClick={(e) => e.target === e.currentTarget && onAt(null)}>
            <motion.img key={p.src} layoutId={`picture-${p.src}`} src={pictureOf(p, 1200)} alt={p.alt} className="max-h-full max-w-full object-contain" style={{ aspectRatio: shape, width: shape > 1 ? '100%' : undefined, height: shape > 1 ? undefined : '100%', borderRadius: 32, background: `center/cover url("${pictureOf(p, 480)}")` }} transition={spring.fly} />
          </div>
          <div className="flex flex-col justify-end gap-4">
            <Face face={face} size={84} looks on={face.color} className="hidden lg:block" />
            <h2 className="loud line-clamp-4 text-[clamp(23px,2.6vw,36px)] text-balance">{p.alt}</h2>
            <p className="say line-clamp-2 text-[16px]">{p.title && !p.alt.startsWith(p.title) ? `${p.title} · ${p.site}` : p.site}</p>
            <div className="flex flex-wrap gap-2">
              <GlassButton size="lg" asChild><a href={p.url} rel="noreferrer noopener">Go to the page</a></GlassButton>
              <GlassButton size="lg" onClick={() => (onAt(null), go(`/read/${p.key}`))}>Read it here</GlassButton>
            </div>
          </div>
        </div>
      </Room>
    </motion.div>
  )
}
