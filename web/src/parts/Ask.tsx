import { AnimatePresence, motion } from 'motion/react'
import { useEffect, useRef, useState } from 'react'
import { type Suggestion, suggest } from '../api'
import { bang } from '../elsewhere'
import { cn, Face, faceFor, FitArea, sound, spring } from '../m5r'
import { set, usePrefs } from '../prefs'
import { go } from '../go'

/** What somebody may be about to ask. Comes back empty until they have typed something. */
export function useSuggestions(text: string, on: boolean) {
  const [all, set] = useState<Suggestion[]>([])
  useEffect(() => {
    if (!on || !text.trim()) return set([])
    const stop = new AbortController()
    const wait = setTimeout(() => void suggest(text, stop.signal).then(set).catch(() => {}), 70)
    return () => (clearTimeout(wait), stop.abort())
  }, [text, on])
  return on && text.trim() ? all : []
}

/**
 * The question, as big as it goes, and under it what it may become. The box has no border: the whole page is the box.
 */
export function Ask({ text, onText, onAsk, autoFocus, busy, className, max, height, grow, lines = 6 }: { /** For the words. With `grow` the list comes on top of it, otherwise it is taken out of it. */ height: number; grow: boolean; text: string; onText: (text: string) => void; onAsk: (text: string) => void; autoFocus?: boolean; busy?: boolean; className?: string; max: number; lines?: number }) {
  const [open, setOpen] = useState(false)
  const [at, setAt] = useState(-1)
  const recent = usePrefs().recent
  const box = useRef<HTMLDivElement>(null)
  const found = useSuggestions(text, open)
  const all: Suggestion[] = (open && !text.trim() ? recent.map((t) => ({ text: t })) : found).filter((s) => s.text.toLowerCase() !== text.trim().toLowerCase()).slice(0, lines)
  const shown = open ? all : []
  const away = open && bang(text)
  useEffect(() => setAt(-1), [text, open])
  const take = (s: Suggestion) => {
    sound.pop()
    if (s.site) return go(`/site/${s.text}`)
    onText(s.text)
    onAsk(s.text)
  }
  return (
    <div
      ref={box}
      role="search"
      className={cn('flex min-h-0 flex-col', className)}
      onFocus={() => setOpen(true)}
      onBlur={(e) => !box.current?.contains(e.relatedTarget) && setOpen(false)}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return
        if (e.key === 'Enter') {
          e.preventDefault()
          if (at >= 0 && shown[at]) take(shown[at])
          else if (text.trim()) onAsk(text.trim())
          ;(document.activeElement as HTMLElement | null)?.blur()
        } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
          if (!shown.length) return
          e.preventDefault()
          sound.tick()
          setAt((n) => ((n + 1 + (e.key === 'ArrowDown' ? 1 : -1) + shown.length + 1) % (shown.length + 1)) - 1)
        } else if (e.key === 'Escape') (document.activeElement as HTMLElement | null)?.blur()
      }}
    >
      <motion.div className="flex" initial={false} animate={{ height: grow ? height : Math.max(110, height - Math.min(shown.length, lines) * (innerWidth < 640 ? 42 : 51)) }} transition={spring.fly}>
      <FitArea value={at >= 0 && shown[at] ? shown[at].text : text} onChange={(t) => onText(t.replace(/\n/g, ' '))} placeholder="Look for anything" label="Look for anything" max={max} min={30} maxLength={300} autoFocus={autoFocus} className={cn('shout text-left text-balance', busy && 'cursor-progress')} />
      </motion.div>
      <AnimatePresence initial={false}>
        {(shown.length > 0 || away) && (
          <motion.ul key="list" aria-label="You may mean" initial={{ height: 0, opacity: 0 }} animate={{ height: 'auto', opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={spring.fly} className="shrink-0 overflow-hidden">
            {away && <li className="loud py-2 text-[clamp(21px,2.4vw,30px)]">Enter goes to {away.name}</li>}
            {shown.map((s, i) => (
              <li key={s.text}>
                <button
                  type="button"
                  // The list must not take the focus from the words before the press is over.
                  onPointerDown={(e) => e.preventDefault()}
                  onClick={() => take(s)}
                  onPointerMove={() => i !== at && at >= 0 && setAt(-1)}
                  className={cn('loud flex w-full min-w-0 items-center gap-3 py-1.5 text-left text-[clamp(20px,2.4vw,30px)] transition-[opacity,transform] duration-200 ease-pop hover:translate-x-2 hover:opacity-100', i === at ? 'translate-x-2 opacity-100' : 'opacity-75')}
                >
                  {s.site && <Face face={faceFor(s.text)} size={34} on="room" />}
                  <span className="truncate pb-1">{s.text}</span>
                </button>
              </li>
            ))}
            {!text.trim() && recent.length > 0 && <li><button type="button" onPointerDown={(e) => e.preventDefault()} className="say py-3 text-[15px] underline decoration-2 underline-offset-4" onClick={() => set({ recent: [] })}>Forget these</button></li>}
          </motion.ul>
        )}
      </AnimatePresence>
    </div>
  )
}
