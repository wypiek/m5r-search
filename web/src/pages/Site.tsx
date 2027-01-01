import { ArrowUpRight, Search } from 'lucide-react'
import { useEffect, useState } from 'react'
import { admin, pictureOf, type Site as Facts, type Small, useGet } from '../api'
import { go, To } from '../go'
import { Big, Face, faceFor, FitText, Room, sound, tell, type ToneName } from '../m5r'
import { GlassButton, GlassInput, GlassTabs } from '../m5r/glass'
import { Keepable, type Thing } from '../parts/Hits'
import { Photo } from '../parts/Pieces'
import { Sheet } from '../parts/Sheet'
import { Top } from '../parts/Top'
import { type Taste, taste, tasteOf, usePrefs } from '../prefs'
import { ago, count, some } from '../words'

const LIKED = [
  { value: 'never', label: 'Never' },
  { value: 'less', label: 'Less' },
  { value: 'as it is', label: 'As it is' },
  { value: 'more', label: 'More' },
] as const

const fame = (n: number) => (n > 85 ? 'Nearly everybody links to it' : n > 65 ? 'Well known' : n > 40 ? 'Known to some' : n > 15 ? 'A quiet place' : 'Hardly anybody knows it')

/** All about one site, in the colour it has everywhere here. */
export function Site({ host }: { host: string }) {
  const { data: site, error } = useGet<Facts>(`/api/site/${encodeURIComponent(host)}`)
  const p = usePrefs()
  const [words, setWords] = useState('')
  const face = faceFor(host)
  const room = face.color as ToneName
  useEffect(() => void (document.title = `${host} · m5r-search`), [host])
  const invite = () => admin('begin', { urls: [`https://${host}/`] }).then(() => tell('On our way', { text: `We will be at ${host} in a moment.`, face })).catch((e: Error) => tell('That did not work', { text: e.message }))
  const unknown = error && !site
  return (
    <Room tone={room} className="flex min-h-dvh flex-col overflow-x-clip">
      <Top look={unknown ? 'sad' : undefined} />
      <main className="flex flex-1 flex-col">
        <div className="relative px-5 sm:px-8">
          <h1 className="shout flex h-[clamp(64px,13vw,190px)]"><FitText max={190} min={28} className="items-center">{host}</FitText></h1>
          <p className="mt-4 max-w-[720px] text-[19px] leading-[1.45] text-pretty">{unknown ? 'We have not been there yet, or it asked us to stay away.' : site?.description}</p>
          {site && (
            <dl className="mt-9 flex flex-wrap items-end gap-x-12 gap-y-6">
              <div><dt className="say mb-3 text-[15px]">{site.pages === 1 ? 'Page' : 'Pages'} we know</dt><dd className="text-room-num"><Big size="clamp(54px,7vw,92px)">{count(site.pages)}</Big></dd></div>
              <div className="pb-1"><dt className="sr-only">Fame</dt><dd className="loud text-[24px]">{fame(site.fame)}</dd></div>
              <div className="pb-1"><dt className="sr-only">Trackers</dt><dd className="loud text-[24px]">{site.trackers < 0.5 ? 'Nobody watches you there' : `About ${some(Math.round(site.trackers), 'tracker')} on a page`}</dd></div>
            </dl>
          )}
          <div className="mt-9 flex flex-wrap items-center gap-3">
            <GlassButton size="lg" icon={<ArrowUpRight />} asChild><a href={`https://${host}/`} rel="noreferrer noopener">Go there</a></GlassButton>
            {site && (
              <form onSubmit={(e) => (e.preventDefault(), words.trim() && go(`/search?${new URLSearchParams({ q: `${words.trim()} site:${host}` })}`))} className="w-64">
                <GlassInput size="lg" start={<Search />} aria-label={`Look on ${host}`} placeholder="Look in here" value={words} onValueChange={(v: string) => setWords(v)} />
              </form>
            )}
            {site?.closed === false || unknown ? p.key && <GlassButton size="lg" onClick={() => void invite()}>Visit it now</GlassButton> : null}
          </div>
          <div className="mt-9 flex flex-wrap items-end justify-between gap-x-10">
            <div className="flex flex-col gap-3 pb-9">
              <p className="say text-[16px]">How much of it do you want in your results?</p>
              <GlassTabs aria-label="How much of it" size="lg" options={LIKED} value={tasteOf(p, host) ?? 'as it is'} onValueChange={(v) => (sound.tick(), taste(host, v === 'as it is' ? null : (v as Taste)))} />
            </div>
            <div className="h-[150px] overflow-hidden px-5 pt-8 sm:mr-10 sm:h-[190px]"><Face face={face} size={230} looks on={room} mood={unknown ? 'sleep' : undefined} /></div>
          </div>
        </div>
        <Sheet label={`Pages on ${host}`}>
          <div className="mx-auto grid max-w-[1360px] gap-x-20 grid-cols-[minmax(0,1fr)] gap-y-16 px-5 py-12 sm:px-8 sm:py-16 min-[1000px]:grid-cols-[repeat(2,minmax(0,1fr))]">
            {site && site.top.length > 0 && <List title="Worth a look" all={site.top} site={host} />}
            {site && site.new.length > 0 && <List title="New there" all={site.new} site={host} dates />}
            {site && site.friends.length > 0 && (
              <section className="min-[1000px]:col-span-2">
                <h2 className="shout mb-8 text-[clamp(38px,5vw,64px)]">It links to</h2>
                <ul className="flex flex-wrap gap-x-7 gap-y-8">{site.friends.map((f) => <li key={f}><To to={`/site/${f}`} className="group flex w-26 flex-col items-center gap-2.5 text-center"><span className="transition-transform duration-300 ease-pop group-hover:-translate-y-2 group-hover:rotate-6"><Face face={faceFor(f)} size={84} /></span><span className="say w-full text-[14px] [overflow-wrap:anywhere]">{f}</span></To></li>)}</ul>
              </section>
            )}
            {unknown && <p className="loud text-[28px]">If it is yours and you want it in here, ask whoever runs this place.</p>}
          </div>
        </Sheet>
      </main>
    </Room>
  )
}

function List({ title, all, site, dates }: { title: string; all: Small[]; site: string; dates?: boolean }) {
  return (
    <section className="min-w-0">
      <h2 className="shout mb-8 text-[clamp(38px,5vw,64px)]">{title}</h2>
      <ol className="flex flex-col gap-5">
        {all.map((s) => {
          const thing: Thing = { key: s.key, url: s.url, site, title: s.title }
          return (
            <li key={s.key}>
              <Keepable thing={thing}>
                <To to={`/read/${s.key}`} className="group flex items-center gap-5 rounded-[26px]">
                  <span className="min-w-0 flex-1">
                    <span className="loud block text-[21px] leading-[1.15] decoration-3 underline-offset-4 group-hover:underline [overflow-wrap:anywhere]">{s.title || s.url}</span>
                    {dates && s.published > 0 && <span className="say mt-1 block text-[14px] text-quiet">{ago(s.published)}</span>}
                  </span>
                  {s.picture && <Photo src={pictureOf(s.picture, 160)} alt="" className="h-16 w-20 shrink-0 rounded-2xl" />}
                </To>
              </Keepable>
            </li>
          )
        })}
      </ol>
    </section>
  )
}
