import { SlidersHorizontal, X } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { type CSSProperties, useEffect, useMemo, useRef, useState } from 'react'
import { answer } from '../answers'
import { type Found, type Hit, type Kind, search, type Seen, type Stats, useGet } from '../api'
import { bang, ELSEWHERE } from '../elsewhere'
import { go, To, usePlace } from '../go'
import { cn, Room, sound, spring, StickerSheet, STICKERS, useMedia } from '../m5r'
import { GlassButton, GlassTabs } from '../m5r/glass'
import { Answer } from '../parts/Answer'
import { Ask } from '../parts/Ask'
import { Crowd } from '../parts/Crowd'
import { Hits, keep, plain, Row } from '../parts/Hits'
import { isTurned, Knobs, middle, useKnobs } from '../parts/Knobs'
import { Eyes, type Look } from '../parts/Logo'
import { Pictures } from '../parts/Pictures'
import { Sheet } from '../parts/Sheet'
import { Somewhere } from '../parts/Somewhere'
import { Top } from '../parts/Top'
import { remember, usePrefs } from '../prefs'
import { dayOf, some, toneFor } from '../words'

const TABS = [
  { value: 'web', label: 'Everything' },
  { value: 'pictures', label: 'Pictures' },
  { value: 'fresh', label: 'Fresh' },
] as const satisfies readonly { value: Kind; label: string }[]

const addressFor = (q: string, kind: Kind = 'web', literal = false, pages = false) => `/search?${new URLSearchParams({ q, ...(kind !== 'web' && { kind }), ...(literal && { literal: '1' }), ...(pages && { pages: '1' }) })}`

function useWindow() {
  const [size, set] = useState({ wide: innerWidth, high: innerHeight })
  useEffect(() => {
    const look = () => set({ wide: innerWidth, high: innerHeight })
    addEventListener('resize', look)
    return () => removeEventListener('resize', look)
  }, [])
  return size
}

type State = { of: string; found: Found | null; hits: Hit[]; pictures: Seen[]; pages: number; busy: boolean; error?: string }
const NOTHING: State = { of: '', found: null, hits: [], pictures: [], pages: 0, busy: false }

/** The results so far. Turning a knob keeps the old ones until the new ones are there, so that they can move. */
function useFound(q: string, kind: Kind, literal: boolean) {
  const knobs = useKnobs()
  const p = usePrefs()
  const taste = [p.more, p.less, p.never, p.langs, p.safe].join('|')
  const of = `${kind}|${literal}|${q}`
  const [state, set] = useState<State>(NOTHING)
  const load = useRef<AbortController>(undefined)
  const fetchPage = (page: number, before: State) => {
    load.current?.abort()
    const stop = (load.current = new AbortController())
    const take = (found: Found) =>
      set({ of, found: page ? before.found : found, hits: page ? [...before.hits, ...found.hits.filter((h) => !before.hits.some((b) => b.key === h.key))] : found.hits, pictures: page ? [...before.pictures, ...found.pictures] : found.pictures, pages: page + 1, busy: false, ...(page && { found: { ...before.found!, more: found.more } }) })
    const got = search(q, { kind, page, knobs, literal }, stop.signal)
    if (!(got instanceof Promise)) return take(got)
    set({ ...before, of, busy: true, error: undefined })
    got.then(take, (e: Error) => e.name !== 'AbortError' && set({ ...before, of, busy: false, error: e.message }))
  }
  useEffect(() => {
    if (!q) return set(NOTHING)
    const same = state.of === of
    const wait = setTimeout(() => fetchPage(0, same ? state : NOTHING), same ? 90 : 0)
    return () => clearTimeout(wait)
  }, [of, knobs, taste])
  useEffect(() => () => load.current?.abort(), [])
  return { ...(state.of === of ? state : { ...NOTHING, busy: Boolean(q) }), next: () => fetchPage(state.pages, state), again: () => fetchPage(0, NOTHING) }
}

export function Search() {
  const { path, params } = usePlace()
  const asked = path === '/search' ? (params.get('q') ?? '').trim() : ''
  const kind = TABS.find((t) => t.value === params.get('kind'))?.value ?? 'web'
  const literal = params.get('literal') === '1'
  const [text, setText] = useState(asked)
  useEffect(() => setText(asked), [asked])
  const given = useMemo(() => (asked ? answer(asked) : null), [asked])
  // What is answered already is not looked for, unless somebody wants the pages too.
  const pages = params.get('pages') === '1'
  const alone = given !== null && !pages && kind === 'web'
  const found = useFound(alone ? '' : asked, kind, literal)
  const size = useWindow()
  const phone = size.wide < 640
  const room = toneFor(text)

  const submit = (q: string, as: Kind = kind) => {
    const away = bang(q)
    if (away) return location.assign(away.url)
    remember(q)
    setText(q)
    if (q === asked) return scrollTo({ top: 0, behavior: 'smooth' })
    sound.send()
    go(addressFor(q, as))
  }

  useEffect(() => {
    document.title = asked ? `${asked} · m5r-search` : 'm5r-search'
  }, [asked])
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || (e.target as HTMLElement).closest('input, textarea, [role="menu"], [role="dialog"], [role="slider"]')) return
      if (e.key === '/') {
        e.preventDefault()
        scrollTo({ top: 0, behavior: 'smooth' })
        const area = document.querySelector<HTMLTextAreaElement>('[role="search"] textarea')
        area?.focus({ preventScroll: true })
        area?.select()
      } else if (e.key === 'j' || e.key === 'k') {
        const all = [...document.querySelectorAll<HTMLAnchorElement>('h2 [data-hit]')]
        const at = all.indexOf(document.activeElement as HTMLAnchorElement)
        const next = all[e.key === 'j' ? at + 1 : Math.max(0, at - 1)]
        if (!next) return
        sound.tick()
        next.focus({ preventScroll: true })
        next.scrollIntoView({ block: 'center', behavior: 'smooth' })
      }
    }
    addEventListener('keydown', key)
    return () => removeEventListener('keydown', key)
  }, [])

  const empty = Boolean(asked) && !alone && !found.busy && !found.error && found.found !== null && !found.hits.length && !found.pictures.length
  const look: Look = found.busy ? 'looking' : empty || found.error ? 'sad' : asked && (alone || found.hits.length) ? 'glee' : 'awake'
  const below = phone ? 240 : 232
  const height = asked ? (phone ? 104 : 168) : Math.max(180, size.high - 80 - below)

  return (
    <Room tone={room} className="flex min-h-dvh flex-col overflow-x-clip">
      <Top look={look} />
      <main className="flex flex-1 flex-col">
        <div className="px-5 sm:px-8">
          <Ask text={text} onText={setText} onAsk={submit} autoFocus={!asked && !phone} busy={found.busy} height={height} grow={Boolean(asked)} max={asked ? (phone ? 62 : 128) : phone ? 92 : 250} lines={phone ? 4 : 5} />
        </div>

        {!asked && (
          <div className="relative mt-auto flex h-[240px] items-end justify-between gap-6 overflow-x-clip px-5 sm:h-[232px] sm:px-8">
            <Crowd room={room} most={phone ? 5 : Math.min(10, Math.floor((size.wide - 480) / 84))} className="overflow-visible" />
            <div className="absolute right-7 bottom-28 sm:right-14 sm:bottom-12"><Somewhere room={room} size={phone ? 92 : 128} /></div>
          </div>
        )}

        {alone && (
          <>
            <motion.div key={asked} initial={{ opacity: 0, y: 60 }} animate={{ opacity: 1, y: 0 }} transition={spring.roll} className="flex flex-1 flex-col justify-center px-5 py-8 sm:px-8"><Answer is={given} q={asked} /></motion.div>
            <p className="say flex flex-wrap gap-x-6 gap-y-2 px-5 pb-9 text-[17px] sm:px-8">
              <To to={addressFor(asked, 'web', false, true)} className="underline decoration-2 underline-offset-4">Pages about this</To>
              <To to={addressFor(asked, 'pictures')} className="underline decoration-2 underline-offset-4">Pictures</To>
            </p>
          </>
        )}
        {asked && !alone && (
          <>
            <div className="flex items-center gap-4 px-5 pt-3 pb-7 sm:px-8">
              <GlassTabs aria-label="What kind" size="lg" options={TABS} value={kind} onValueChange={(k) => (sound.tick(), go(addressFor(asked, k, literal, pages || given !== null), 'replace'))} />
            </div>
            <Sheet label="What we found"><Results q={asked} kind={kind} literal={literal} state={found} empty={empty} onAsk={submit} /></Sheet>
          </>
        )}
      </main>
    </Room>
  )
}

function Results({ q, kind, literal, state, empty, onAsk }: { q: string; kind: Kind; literal: boolean; state: ReturnType<typeof useFound>; empty: boolean; onAsk: (q: string) => void }) {
  const { found, hits, pictures, busy, error, next, again } = state
  const knobs = useKnobs()
  const side = useMedia('(min-width: 1080px)')
  const [tune, setTune] = useState(false)
  const word = 'underline decoration-3 underline-offset-4'
  return (
    <div className={cn('mx-auto grid max-w-[1360px] gap-x-16 px-5 pt-9 pb-32 sm:px-8 min-[1080px]:pt-12', kind !== 'pictures' && 'min-[1080px]:grid-cols-[minmax(0,1fr)_340px]')}>
      <div className="min-w-0">
        {error && (
          <div className="flex flex-col items-start gap-5 py-10">
            <p className="loud text-[32px]">{error}</p>
            <GlassButton size="lg" onClick={again}>Try again</GlassButton>
          </div>
        )}
        {found?.instead && <p className="loud mb-9 text-[24px] leading-tight">This is for {found.instead}. <To to={addressFor(q, kind, true)} className={word}>No, really {q}</To></p>}
        {found?.meant && !literal && <p className="loud mb-9 text-[24px] leading-tight">Did you mean <To to={addressFor(found.meant, kind)} className={word}>{found.meant}</To>?</p>}
        {found?.loose && hits.length > 0 && <p className="say mb-8 text-[16px]">Hardly any page has all of these words, so here is what comes close.</p>}
        {empty && <Nothing q={q} turned={isTurned(knobs)} kind={kind} />}

        {kind === 'web' && <Hits hits={hits} best={!found?.loose && knobs.fresh === 0 && knobs.famous === 0} />}
        {kind === 'fresh' && <Fresh hits={hits} />}
        {kind === 'pictures' && <Pictures all={pictures} />}
        {busy && !found && <Waiting />}

        {found?.more && !busy && <button type="button" onClick={() => (sound.pop(), next())} className="shout mt-14 block text-[clamp(44px,7vw,84px)] transition-transform duration-300 ease-pop hover:translate-x-3">More</button>}
      </div>

      {side && kind !== 'pictures' && (
        <aside className="sticky top-8 flex h-fit flex-col gap-10">
          <Tuning found={found} busy={busy} />
          {hits.length > 0 && (
            <div>
              <h3 className="loud mb-4 text-[22px] text-balance">Stick one on a page to keep it</h3>
              <StickerSheet size={56} stickers={STICKERS.slice(0, 8)} onTap={() => hits[0] && keep(plain(hits[0]))} />
            </div>
          )}
          {!empty && <Around found={found} q={q} onAsk={onAsk} />}
        </aside>
      )}
      {(!side || kind === 'pictures') && hits.length + pictures.length > 0 && <div className="mt-16"><Around found={found} q={q} onAsk={onAsk} /></div>}

      {!side && kind !== 'pictures' && hits.length > 0 && (
        <>
          <div className="pointer-events-none fixed inset-x-0 bottom-5 z-30 flex justify-center">
            <GlassButton size="xl" className="pointer-events-auto" icon={tune ? <X /> : <SlidersHorizontal />} aria-expanded={tune} onClick={() => (sound.pop(), setTune(!tune))}>{tune ? 'Done' : 'Tune'}</GlassButton>
          </div>
          <AnimatePresence>
            {tune && (
              <motion.div initial={{ y: '115%' }} animate={{ y: 0 }} exit={{ y: '115%', transition: { duration: 0.2 } }} transition={spring.fly} className="fixed inset-x-3 bottom-26 z-20 mx-auto max-w-[420px]">
                <Tuning found={found} busy={busy} />
              </motion.div>
            )}
          </AnimatePresence>
        </>
      )}
    </div>
  )
}

function Tuning({ found, busy }: { found: Found | null; busy: boolean }) {
  const turned = isTurned(useKnobs())
  return (
    <div className="relative">
      <Knobs found={found} busy={busy} />
      <AnimatePresence>{turned && <motion.button type="button" initial={{ opacity: 0, y: -10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} onClick={() => (sound.pop(), middle())} className="say absolute top-full right-3 mt-2 text-[14px] underline decoration-2 underline-offset-4 max-[1079px]:hidden">All back to the middle</motion.button>}</AnimatePresence>
    </div>
  )
}

const Around = ({ found, q, onAsk }: { found: Found | null; q: string; onAsk: (q: string) => void }) => (
  <>
    {found && found.related.length > 0 && (
      <div>
        <h3 className="loud mb-4 text-[22px]">Around this</h3>
        <ul className="flex flex-col gap-2.5">{found.related.map((r) => <li key={r}><button type="button" onClick={() => onAsk(r)} className="say text-left text-[17px] underline decoration-ink/20 decoration-2 underline-offset-4 hover:decoration-ink">{r}</button></li>)}</ul>
      </div>
    )}
    <div className="mt-10 min-[1080px]:mt-0">
      <h3 className="loud mb-4 text-[22px]">Or ask somebody else</h3>
      <p className="say flex flex-wrap gap-x-4 gap-y-2 text-[16px]">{ELSEWHERE.slice(0, 6).map((e) => <a key={e.name} href={e.url + encodeURIComponent(q)} rel="noreferrer noopener" className="underline decoration-ink/20 decoration-2 underline-offset-4 hover:decoration-ink">{e.name}</a>)}</p>
    </div>
  </>
)

function Nothing({ q, turned, kind }: { q: string; turned: boolean; kind: Kind }) {
  const words = q.split(/\s+/)
  const { data: stats } = useGet<Stats>('/api/stats')
  const young = stats && stats.pages < 300
  return (
    <div className="py-4" style={{ '--eye': 'var(--paper)' } as CSSProperties}>
      <Eyes look="sad" className="mb-9 w-44" />
      <h2 className="shout text-[clamp(56px,9vw,124px)]">Nothing</h2>
      <p className="mt-6 max-w-[520px] text-[19px] leading-[1.45]">
        {young ? `We have only just opened, and know ${some(stats.pages, 'page')} so far.${stats.crawling ? ' More are on their way in. Come back in a while.' : ''}` : kind === 'pictures' ? 'No picture we know is called that.' : 'We have not seen a page about that yet. We only know what we have been to ourselves.'}
      </p>
      <div className="mt-8 flex flex-wrap gap-2">
        {turned && <GlassButton size="lg" onClick={middle}>Knobs back to the middle</GlassButton>}
        {kind !== 'web' && <GlassButton size="lg" onClick={() => go(addressFor(q), 'replace')}>Look at everything</GlassButton>}
        {words.length > 2 && <GlassButton size="lg" onClick={() => go(addressFor([...words].sort((a, b) => b.length - a.length).slice(0, 2).join(' ')))}>Only the two longest words</GlassButton>}
        <GlassButton size="lg" onClick={() => go('/crawl')}>See what we know</GlassButton>
      </div>
      <p className="say mt-12 flex flex-wrap gap-x-5 gap-y-2 text-[17px]">Somebody else may know: {ELSEWHERE.slice(0, 8).map((e) => <a key={e.name} href={e.url + encodeURIComponent(q)} rel="noreferrer noopener" className="underline decoration-2 underline-offset-4">{e.name}</a>)}</p>
    </div>
  )
}

const Waiting = () => (
  <div role="status" aria-label="Looking" className="flex animate-pulse flex-col gap-10">
    <div className="h-64 rounded-card bg-soft" />
    {[0, 1, 2].map((i) => <div key={i} className="flex gap-5"><div className="size-13 shrink-0 rounded-full bg-soft" /><div className="h-24 flex-1 rounded-[28px] bg-soft" /></div>)}
  </div>
)

/** By the day, the newest first. */
function Fresh({ hits }: { hits: Hit[] }) {
  const days = useMemo(() => {
    const all = new Map<string, Hit[]>()
    for (const h of [...hits].sort((a, b) => b.published - a.published)) all.set(dayOf(h.published), [...(all.get(dayOf(h.published)) ?? []), h])
    return [...all]
  }, [hits])
  return (
    <div className="flex flex-col gap-16">
      {days.map(([day, all]) => (
        <section key={day}>
          <h2 className="shout mb-8 text-[clamp(44px,6vw,76px)]">{day}<span className="sr-only">, {some(all.length, 'page')}</span></h2>
          <ol className="flex flex-col gap-11">{all.map((h) => <motion.li key={h.key} layout="position" initial={{ opacity: 0, y: 26 }} animate={{ opacity: 1, y: 0 }} transition={spring.fly}><Row hit={h} /></motion.li>)}</ol>
        </section>
      ))}
    </div>
  )
}
