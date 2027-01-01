import { AnimatePresence, motion } from 'motion/react'
import { type CSSProperties, useEffect, useState } from 'react'
import { go, To } from '../go'
import { cn, Face, faceFor, Room, spring, standOut, StickerArt, StickerSheet, type ToneName, useMedia } from '../m5r'
import { GlassButton } from '../m5r/glass'
import { Keepable } from '../parts/Hits'
import { Top } from '../parts/Top'
import { type Kept, usePrefs } from '../prefs'
import { ago } from '../words'

/** The pages somebody has put a sticker on. They are in this browser and nowhere else. */
export function Stuck() {
  const kept = usePrefs().kept
  const [only, setOnly] = useState<string | null>(null)
  useEffect(() => void (document.title = 'Stuck · m5r-search'), [])
  const used = [...new Set(kept.flatMap((k) => k.stickers.map((s) => s.sticker)))]
  const shown = only && used.includes(only as never) ? kept.filter((k) => k.stickers.some((s) => s.sticker === only)) : kept
  // Put where there is most room, so that they lie like a wall and not like a table.
  const wide = [useMedia('(min-width: 1180px)'), useMedia('(min-width: 720px)')]
  const columns: Kept[][] = Array.from({ length: wide[0] ? 3 : wide[1] ? 2 : 1 }, () => [])
  const high = columns.map(() => 0)
  for (const k of shown) {
    const at = high.indexOf(Math.min(...high))
    columns[at].push(k)
    high[at] += 150 + k.title.length * 1.6
  }
  return (
    <Room tone="lilac" className="flex min-h-dvh flex-col overflow-x-clip">
      <Top />
      <main className="flex-1 px-5 pt-4 pb-28 sm:px-8">
        <h1 className="shout text-[clamp(60px,12vw,190px)]">Stuck</h1>
        {kept.length === 0 ? (
          <div className="mt-8 flex max-w-[620px] flex-col items-start gap-8">
            <p className="text-[21px] leading-[1.45]">Put a sticker on a page you find and it stays here, until you peel it off again. Only in this browser. We do not know what you like.</p>
            <div className="flex -rotate-3 gap-4"><StickerArt id="heart" size={104} /><StickerArt id="eyes" size={104} /><StickerArt id="wow" size={104} /></div>
            <GlassButton size="xl" onClick={() => go('/')}>Find one</GlassButton>
          </div>
        ) : (
          <>
            {used.length > 1 && (
              <div role="group" aria-label="Only with this sticker" className="mt-7 -ml-2 flex flex-wrap gap-1">
                {used.map((s) => <button key={s} type="button" aria-pressed={only === s} aria-label={s} onClick={() => setOnly(only === s ? null : s)} className={cn('rounded-2xl p-2 transition-[opacity,transform] duration-200 ease-pop hover:scale-110', only && only !== s && 'opacity-35')}><StickerArt id={s} size={52} /></button>)}
              </div>
            )}
            <div className="mt-10 flex gap-6">
              {columns.map((all, n) => (
                <ul key={n} className="flex min-w-0 flex-1 flex-col gap-6">
                  <AnimatePresence initial={false} mode="popLayout">
                    {all.map((k) => <motion.li key={k.key} layout exit={{ scale: 0.6, rotate: 12, opacity: 0 }} transition={spring.fly}><Card kept={k} /></motion.li>)}
                  </AnimatePresence>
                </ul>
              ))}
            </div>
            <div className="mt-16 max-w-[520px]"><p className="loud mb-5 text-[24px]">There are more where those came from</p><StickerSheet size={60} /></div>
          </>
        )}
      </main>
    </Room>
  )
}

function Card({ kept }: { kept: Kept }) {
  const face = faceFor(kept.site)
  const t = standOut(face.color as ToneName, 'lilac')
  return (
    <Keepable thing={kept} size={78}>
      <div className="relative flex flex-col gap-7 rounded-card p-6" style={{ background: t.bg, color: t.ink, '--room': t.bg } as CSSProperties}>
        <a href={kept.url} rel="noreferrer noopener" className="loud pr-12 text-[27px] text-balance [overflow-wrap:anywhere]">{kept.title}</a>
        <div className="say flex items-center gap-2.5 text-[15px]">
          <To to={`/site/${kept.site}`} className="flex min-w-0 items-center gap-2.5"><Face face={face} size={34} on={t.bg === `var(--${face.color})` ? face.color : undefined} /><span className="truncate">{kept.site}</span></To>
          <To to={`/read/${kept.key}`} className="ml-auto shrink-0 underline decoration-2 underline-offset-4" title={`Kept ${ago(kept.at / 1000)}`}>Read it here</To>
        </div>
      </div>
    </Keepable>
  )
}
