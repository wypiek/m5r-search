import { Ellipsis } from 'lucide-react'
import { motion } from 'motion/react'
import { type CSSProperties, memo, type ReactNode, useState } from 'react'
import { type Hit, pictureOf } from '../api'
import { go, To } from '../go'
import { cn, Face, faceFor, newStuck, sound, spring, Sticky, STICKERS, tone as toneOf } from '../m5r'
import { GlassDropdownMenu, GlassDropdownMenuContent, GlassDropdownMenuItem, GlassDropdownMenuSeparator, GlassDropdownMenuTrigger } from '../m5r/glass'
import { type Kept, set, type Taste, taste, tasteOf, usePrefs } from '../prefs'
import { ago, trail } from '../words'
import { Photo, Pieces } from './Pieces'

/** Everything that can be stuck to, whether it came from a search or from somewhere else. */
export type Thing = Pick<Kept, 'key' | 'url' | 'site' | 'title'>
export const plain = (h: Hit): Thing => ({ key: h.key, url: h.url, site: h.site, title: h.title.map((p) => p.text).join('') })
export const keep = (thing: Thing, one = newStuck(STICKERS[Math.floor(Math.random() * STICKERS.length)], 0.93, 0.2)) =>
  set((p) => {
    const was = p.kept.find((k) => k.key === thing.key)
    return { kept: [{ ...(was ?? { ...thing, at: Date.now(), stickers: [] }), stickers: [...(was?.stickers ?? []), one] }, ...p.kept.filter((k) => k.key !== thing.key)] }
  })
export const peel = (key: string, id: string) => set((p) => ({ kept: p.kept.map((k) => (k.key === key ? { ...k, stickers: k.stickers.filter((s) => s.id !== id) } : k)).filter((k) => k.stickers.length) }))

/** A page that takes stickers. One with a sticker on it is kept. */
export function Keepable({ thing, children, className, size = 70 }: { thing: Thing; children: ReactNode; className?: string; size?: number }) {
  const kept = usePrefs().kept.find((k) => k.key === thing.key)
  return <Sticky stickers={kept?.stickers ?? []} onStick={(s) => keep(thing, s)} onPeel={(id) => peel(thing.key, id)} size={size} className={className}>{children}</Sticky>
}

const SAY: Record<Taste, string> = { more: 'More from here', less: 'Less from here', never: 'Never from here' }
/** What can be done with a result besides going there. */
export function More({ thing }: { thing: Thing }) {
  const p = usePrefs()
  const now = tasteOf(p, thing.site)
  const item = 'say !text-[15px]'
  return (
    <GlassDropdownMenu over="edge">
      <GlassDropdownMenuTrigger asChild>
        <button type="button" aria-label={`More about ${thing.title}`} className="grid size-9 place-items-center rounded-full opacity-45 transition-opacity hover:opacity-100 focus-visible:opacity-100 data-[popup-open]:opacity-100"><Ellipsis size={20} /></button>
      </GlassDropdownMenuTrigger>
      <GlassDropdownMenuContent side="bottom" align="end" className="min-w-52">
        <GlassDropdownMenuItem className={item} onClick={() => go(`/read/${thing.key}`)}>Read it here</GlassDropdownMenuItem>
        <GlassDropdownMenuItem className={item} onClick={() => go(`/site/${thing.site}`)}>About {thing.site}</GlassDropdownMenuItem>
        <GlassDropdownMenuItem className={item} onClick={() => keep(thing)}>Put a sticker on it</GlassDropdownMenuItem>
        <GlassDropdownMenuSeparator />
        {(['more', 'less', 'never'] as const).map((t) => (
          <GlassDropdownMenuItem key={t} className={item} onClick={() => (sound.tick(), taste(thing.site, now === t ? null : t))}>{now === t ? 'As before' : SAY[t]}</GlassDropdownMenuItem>
        ))}
      </GlassDropdownMenuContent>
    </GlassDropdownMenu>
  )
}

/** Who, when, how long, and who was watching the door. */
function Facts({ hit, className }: { hit: Hit; className?: string }) {
  const all = [
    hit.published > 0 && ago(hit.published),
    hit.minutes > 1 && (hit.minutes > 60 ? 'A very long read' : `${hit.minutes} min to read`),
    hit.trackers > 0 && `${hit.trackers} ${hit.trackers === 1 ? 'tracker' : 'trackers'}`,
  ].filter(Boolean)
  if (!all.length && !hit.missing.length) return null
  return (
    <p className={cn('say flex flex-wrap gap-x-4 gap-y-1 text-[14px]', className)}>
      {all.map((a) => <span key={String(a)}>{a}</span>)}
      {hit.missing.length > 0 && <span>Without <s>{hit.missing.join(', ')}</s></span>}
    </p>
  )
}

const Out = ({ hit, className, children, twice }: { hit: Hit; className?: string; children: ReactNode; /** Somebody who listens has heard this link already. */ twice?: boolean }) => {
  const newTab = usePrefs().newTab
  return <a data-hit {...(twice && { 'aria-hidden': true, tabIndex: -1 })} href={hit.url} rel="noreferrer noopener" target={newTab ? '_blank' : undefined} className={className}>{children}</a>
}

/** The first one, in the colour of whoever wrote it. */
export const Best = memo(function Best({ hit }: { hit: Hit }) {
  const face = faceFor(hit.site)
  const t = toneOf(face.color)
  const [photo, setPhoto] = useState(hit.picture !== null)
  const wide = photo && hit.picture
  return (
    <div className="group/best">
      <div className="flex items-end gap-3 overflow-hidden pl-6" style={{ height: 78, marginBottom: -1 }}>
        <button type="button" aria-label={`About ${hit.site}`} onClick={() => go(`/site/${hit.site}`)} className="shrink-0 self-start pt-4"><span className="block translate-y-1 transition-transform duration-300 ease-pop group-hover/best:-translate-y-1.5"><Face face={face} size={80} looks /></span></button>
        <span className="say min-w-0 truncate pb-2.5 text-[17px]">{hit.site}{trail(hit.url).length > 0 && <span className="ml-2 text-quiet">{trail(hit.url).join(' › ')}</span>}</span>
      </div>
      <Keepable thing={plain(hit)} size={88}>
        <article className="relative isolate overflow-hidden rounded-card" style={{ background: t.bg, color: t.ink, '--room': t.bg } as CSSProperties}>
          <div className={cn('grid', wide && 'sm:grid-cols-[minmax(0,1fr)_38%]')}>
            <div className="flex flex-col gap-4 p-6 sm:p-8">
              <h2 className="loud text-[clamp(27px,3.5vw,44px)] text-balance hyphens-auto [overflow-wrap:anywhere]"><Out hit={hit} className="after:absolute after:inset-0 after:content-[''] focus-visible:outline-none after:rounded-card focus-visible:after:outline-3 focus-visible:after:-outline-offset-8"><Pieces all={hit.title} /></Out></h2>
              {hit.text.length > 0 && <p className="text-[17px] leading-[1.45] [overflow-wrap:anywhere] sm:text-[18px]"><Pieces all={hit.text} /></p>}
              <Facts hit={hit} className="mt-auto" />
            </div>
            {wide && <div className="relative min-h-44 sm:min-h-0"><Photo src={pictureOf(hit.picture!, 480)} alt={hit.picture!.alt} className="absolute inset-0 size-full !bg-transparent" onGone={() => setPhoto(false)} /></div>}
          </div>
          <div className="absolute top-3 right-3 z-10 rounded-full" style={wide ? { background: t.bg } : undefined}><More thing={plain(hit)} /></div>
        </article>
      </Keepable>
      {hit.also.length > 0 && <Also hit={hit} className="mt-5 pl-2 sm:pl-8" />}
    </div>
  )
})

const Also = ({ hit, className }: { hit: Hit; className?: string }) => (
  <ul aria-label={`More from ${hit.site}`} className={cn('grid gap-x-8 gap-y-2 sm:grid-cols-2', className)}>
    {hit.also.map((a) => <li key={a.key} className="min-w-0"><a href={a.url} rel="noreferrer noopener" className="say block truncate text-[16px] underline decoration-ink/20 decoration-2 underline-offset-4 hover:decoration-ink">{a.title}</a></li>)}
  </ul>
)

/** All the others. Paper, with a face in front. */
export const Row = memo(function Row({ hit }: { hit: Hit }) {
  const face = faceFor(hit.site)
  const [photo, setPhoto] = useState(hit.picture !== null)
  const crumbs = trail(hit.url)
  return (
    <Keepable thing={plain(hit)}>
      <article className="on-paper group/row relative grid grid-cols-[minmax(0,1fr)_auto] gap-x-5 rounded-[28px] sm:grid-cols-[52px_minmax(0,1fr)_auto]" style={{ '--pen': `var(--${face.color})` } as CSSProperties}>
        <To to={`/site/${hit.site}`} aria-label={`About ${hit.site}`} className="hidden pt-1 sm:block"><span className="block transition-transform duration-300 ease-pop group-hover/row:scale-110 group-hover/row:-rotate-6"><Face face={face} size={52} /></span></To>
        <div className="min-w-0">
          <p className="say mb-1.5 flex min-w-0 items-center gap-2 text-[14.5px]">
            <To to={`/site/${hit.site}`} aria-hidden tabIndex={-1} className="sm:hidden"><Face face={face} size={26} /></To>
            <span className="truncate">{hit.site}{crumbs.length > 0 && <span className="ml-1.5 text-quiet">{crumbs.join(' › ')}</span>}</span>
            <span className="-my-2 -mr-2 ml-auto sm:ml-0"><More thing={plain(hit)} /></span>
          </p>
          <h2 className="loud text-[clamp(21px,2.1vw,26px)] leading-[1.12] [overflow-wrap:anywhere]"><Out hit={hit} className="decoration-3 underline-offset-4 hover:underline"><Pieces all={hit.title} /></Out></h2>
          {hit.text.length > 0 && <p className="mt-2 line-clamp-3 text-[16px] leading-[1.48] [overflow-wrap:anywhere]"><Pieces all={hit.text} /></p>}
          <Facts hit={hit} className="mt-2.5 text-quiet" />
          {hit.also.length > 0 && <Also hit={hit} className="mt-4" />}
        </div>
        {photo && hit.picture && <Out hit={hit} twice className="mt-8 h-fit sm:mt-1"><Photo src={pictureOf(hit.picture, 480)} alt="" className="h-20 w-20 rounded-[20px] sm:h-28 sm:w-36 sm:rounded-3xl" onGone={() => setPhoto(false)} /></Out>}
      </article>
    </Keepable>
  )
})

/** The list. When the knobs turn, everybody walks to their new place. */
export const Hits = ({ hits, best }: { hits: Hit[]; best: boolean }) => (
  <ol className="flex flex-col gap-11">
    {hits.map((h, i) => (
      <motion.li key={h.key} layout="position" initial={{ opacity: 0, y: 26 }} animate={{ opacity: 1, y: 0 }} transition={{ ...spring.fly, delay: Math.min(i % 10, 7) * 0.025, layout: spring.fly }}>
        {i === 0 && best ? <Best hit={h} /> : <Row hit={h} />}
      </motion.li>
    ))}
  </ol>
)
