import { AnimatePresence, motion } from 'motion/react'
import { type CSSProperties, useEffect, useMemo, useRef, useState } from 'react'
import { admin, type Stats, useGet, type Visit } from '../api'
import { go, To } from '../go'
import { Face, faceFor, Hardware, type Mood, Room, sound, spring, tell } from '../m5r'
import { GlassButton, GlassInput } from '../m5r/glass'
import { LCDDisplay, Meter, Panel, Switch } from '../m5r/hardware'
import { Top } from '../parts/Top'
import { usePrefs } from '../prefs'
import { bytes, count, digits, some } from '../words'

const FEELS: Record<Visit['what'], { mood?: Mood; say: string }> = {
  new: { mood: 'wow', say: 'Never seen before' },
  changed: { mood: 'glee', say: 'Has something new' },
  same: { say: 'Still the same' },
  moved: { say: 'Has moved' },
  list: { say: 'Gave us a list' },
  waiting: { mood: 'sleep', say: 'Asked us to wait' },
  refused: { mood: 'sad', say: 'Would rather not' },
  failed: { mood: 'sad', say: 'Did not answer' },
  gone: { mood: 'sad', say: 'Is gone' },
  'left out': { say: 'Not for us' },
}
type Guest = Visit & { times: number }

/** Who is being visited, as it happens. Handed on twice a second, so that it can be watched. */
function useLive(most: number) {
  const [guests, setGuests] = useState<Guest[]>([])
  const [latest, setLatest] = useState<Visit | null>(null)
  useEffect(() => {
    const live = new EventSource('/api/live')
    let waiting: Visit[] = []
    live.onmessage = (e) => waiting.push(JSON.parse(e.data))
    const timer = setInterval(() => {
      if (!waiting.length) return
      const now = waiting
      waiting = []
      const found = now.findLast((v) => v.title && (v.what === 'new' || v.what === 'changed'))
      if (found) setLatest(found)
      setGuests((was) => {
        const all = new Map(was.map((g) => [g.site, g]))
        // Where they stand stays, so that one can be watched. Only who was quiet the longest goes.
        for (const v of now) all.set(v.site, { ...v, times: (all.get(v.site)?.times ?? 0) + 1 })
        const quiet = [...all.values()].sort((a, b) => a.at - b.at).slice(0, Math.max(0, all.size - most))
        for (const q of quiet) all.delete(q.site)
        return [...all.values()]
      })
    }, 500)
    return () => (live.close(), clearInterval(timer))
  }, [most])
  return { guests, latest }
}

export function Crawl() {
  const phone = innerWidth < 640
  const most = phone ? 15 : 32
  const { guests, latest } = useLive(most)
  const { data: s } = useGet<Stats>('/api/stats', 2500)
  const key = usePrefs().key
  const [url, setUrl] = useState('')
  const [on, setOn] = useState<boolean | null>(null)
  useEffect(() => void (document.title = 'Out there · m5r-search'), [])
  useEffect(() => setOn(null), [s?.crawling])
  // The minute that is not over yet says too little.
  const pace = s ? Math.max(s.minutes.at(-1) ?? 0, s.minutes.at(-2) ?? 0) : 0
  const top = useMemo(() => Math.max(60, ...(s?.minutes ?? [])), [s])
  const full = Boolean(s && s.pages >= s.most && pace === 0)
  const quiet = Boolean(s && (!s.on || !s.crawling || (pace === 0 && !guests.length)))
  // Nobody out there: then everybody we know is at home.
  const wall: Guest[] = guests.length || !s ? guests : s.biggest.slice(0, most).map((b) => ({ what: 'waiting', site: b.site, title: b.title, url: '', at: 0, times: 0 }))
  const begin = () => {
    const at = url.trim()
    if (!at) return
    const full = /^https?:\/\//.test(at) ? at : `https://${at}`
    admin('begin', { urls: [full] }).then(() => (sound.send(), setUrl(''), tell('On our way', { text: at }))).catch((e: Error) => tell('That did not work', { text: e.message }))
  }
  const turn = (to: boolean) => {
    setOn(to)
    sound.tick()
    admin('pause', { paused: !to }).catch((e: Error) => (setOn(null), tell('That did not work', { text: e.message })))
  }
  return (
    <Room tone="pitch" className="flex min-h-dvh flex-col overflow-x-clip">
      <Top look={quiet ? 'asleep' : 'looking'} />
      <main className="grid flex-1 grid-cols-[minmax(0,1fr)] content-start gap-x-16 gap-y-14 px-5 pt-4 pb-20 sm:px-8 min-[1000px]:grid-cols-[minmax(0,1fr)_380px]">
        <div className="min-w-0">
          <h1 className="shout text-[clamp(40px,13vw,54px)] sm:text-[clamp(54px,10vw,160px)]">{quiet ? 'Asleep' : 'Out there'}</h1>
          <div className="mt-8 flex min-h-24 max-w-[760px] flex-col justify-start">
            <AnimatePresence mode="popLayout" initial={false}>
              {latest && !quiet && (
                <motion.a key={latest.url} href={latest.url} rel="noreferrer noopener" initial={{ y: 40, opacity: 0 }} animate={{ y: 0, opacity: 1 }} exit={{ y: -40, opacity: 0 }} transition={spring.fly} className="block">
                  <span className="say block text-[16px]">{latest.what === 'new' ? 'Just found' : 'Something new'} on {latest.site}</span>
                  <span className="loud mt-1.5 line-clamp-2 text-[clamp(22px,2.6vw,34px)] text-balance">{latest.title}</span>
                </motion.a>
              )}
              {quiet && <p key="quiet" className="text-[19px] leading-[1.45]">{full ? 'We know as many pages as fit in here. We only go back to look what has changed.' : s?.on && s.crawling ? 'Nothing to do just now. We have been everywhere we know of, and go back later to look what has changed.' : 'Nobody sends us out at the moment. What we know is still here.'}</p>}
            </AnimatePresence>
          </div>
          <ul aria-label="Who we are visiting" className="mt-10 grid grid-cols-[repeat(auto-fill,minmax(88px,1fr))] gap-x-4 gap-y-7 sm:grid-cols-[repeat(auto-fill,minmax(104px,1fr))]">
            <AnimatePresence mode="popLayout" initial={false}>
              {wall.map((g) => (
                <motion.li key={g.site} layout initial={{ scale: 0, rotate: -40 }} animate={{ scale: 1, rotate: 0 }} exit={{ scale: 0, opacity: 0 }} transition={spring.pop}>
                  <button type="button" onClick={() => go(`/site/${g.site}`)} title={g.times ? `${FEELS[g.what].say}: ${g.title || g.url}` : g.site} className="group flex w-full flex-col items-center gap-2 text-center">
                    <motion.span key={g.times} initial={g.times > 1 ? { y: -13, rotate: g.times % 2 ? 7 : -7 } : false} animate={{ y: 0, rotate: 0 }} transition={spring.pop}><Face face={faceFor(g.site)} size={phone ? 74 : 86} on="pitch" mood={FEELS[g.what].mood} /></motion.span>
                    <span className="say w-full truncate text-[13px]">{g.site}</span>
                    {g.times > 0 && <span className="sr-only">{FEELS[g.what].say}</span>}
                  </button>
                </motion.li>
              ))}
            </AnimatePresence>
          </ul>
        </div>

        <aside className="flex h-fit flex-col gap-12 min-[1000px]:sticky min-[1000px]:top-8">
          <Hardware className="w-full">
            <Panel screws className="w-full rounded-[30px]" style={{ '--analog-panel-screw-safe-inline': '32px', '--analog-panel-screw-safe-block': '46px' } as CSSProperties}>
              <div className="flex flex-col gap-7">
                <LCDDisplay align="left" value={s ? count(s.pages) : '····'} valueClassName={digits(s ? count(s.pages) : '')} label="Pages" size="lg" className="w-full *:w-full" units={s ? bytes(s.bytes) : ' '} />
                <div>
                  <Meter value={Math.min(pace, top)} min={0} max={top} ballistics="vu" orientation="horizontal" variant="display" tone="success" segments={26} aria-label="Visits a minute" className="w-full" />
                  <p className="say mt-3 text-[14px] text-white">{some(pace, 'visit')} a minute</p>
                </div>
                {s?.admin && key && (
                  <label className="flex items-center justify-between"><span className="say text-[17px] text-white">Out and about</span><Switch aria-label="Out and about" checked={on ?? s.crawling} onCheckedChange={turn} /></label>
                )}
              </div>
            </Panel>
          </Hardware>
          {s && <p className="text-[18px] leading-[1.5]">We have been to {some(s.sites, 'site')} and heard of {some(s.heard, 'page')}. There is room for {count(s.most)}. Everything you find here, we went and read ourselves.</p>}
          {s?.admin && key ? (
            <form onSubmit={(e) => (e.preventDefault(), begin())} className="flex flex-col items-start gap-3">
              <GlassInput size="lg" className="w-full" aria-label="Send us to a site" placeholder="Send us to a site" value={url} onValueChange={(v: string) => setUrl(v)} autoCapitalize="none" spellCheck={false} />
              <GlassButton size="lg" type="submit" disabled={!url.trim()}>Go and look</GlassButton>
            </form>
          ) : null}
          <p className="say text-[16px]"><To to="/bot" className="underline decoration-2 underline-offset-4">Is it your site, and you would rather not?</To></p>
        </aside>
      </main>
    </Room>
  )
}
