import { ArrowUpRight, Square, Volume2 } from 'lucide-react'
import { type CSSProperties, useEffect, useState } from 'react'
import { type Page, pictureOf, useGet } from '../api'
import { back, go, To } from '../go'
import { Face, faceFor, Room, sound, type ToneName, TurnDial, useMedia } from '../m5r'
import { GlassButton } from '../m5r/glass'
import { Keepable, keep, type Thing } from '../parts/Hits'
import { Photo } from '../parts/Pieces'
import { Sheet } from '../parts/Sheet'
import { Top } from '../parts/Top'
import { ago, some } from '../words'
import { Lost } from './Lost'

/** Has the browser read it out. In pieces, because some of them stop after fifteen seconds of one. */
function useVoice(page: Page | undefined) {
  const [at, setAt] = useState<number | null>(null)
  const able = 'speechSynthesis' in window
  const on = at !== null
  useEffect(() => {
    if (!on || !page) return
    const say = (i: number) => {
      const block = page.blocks[i]
      if (!block) return setAt(null)
      setAt(i)
      const words = new SpeechSynthesisUtterance(block.text)
      words.lang = page.lang
      words.onend = () => say(i + 1)
      speechSynthesis.speak(words)
    }
    say(0)
    return () => speechSynthesis.cancel()
  }, [on, page])
  return { at, able, turn: () => setAt(on ? null : 0) }
}

const SIZES = [15, 16.5, 18, 19.5, 21.5, 24, 27, 31]
let left = 3

/** The words of a page and nothing else: no boxes to close, nobody counting. */
export function Read({ id }: { id: string }) {
  const { data: page, error } = useGet<Page>(`/api/page/${id}`)
  const voice = useVoice(page)
  const [size, setSize] = useState(left)
  const side = useMedia('(min-width: 1080px)')
  useEffect(() => {
    if (page) document.title = `${page.title || page.site} · m5r-search`
  }, [page])
  if (error && !page) return <Lost say="We do not have that page any more.">{error}</Lost>
  if (!page) return <Room tone="lemon" className="min-h-dvh"><Top look="looking" /></Room>
  const face = faceFor(page.site)
  const thing: Thing = { key: page.key, url: page.url, site: page.site, title: page.title || page.site }
  // The title is up there already.
  const blocks = page.blocks.filter((b, i) => !(i < 3 && b.heading && b.text === thing.title))
  const picture = page.pictures.find((p) => p.wide >= 400 || !p.wide)
  const turn = (to: number) => {
    const next = Math.min(SIZES.length - 1, Math.max(0, to))
    setSize((left = next))
  }
  return (
    <Room tone={face.color as ToneName} className="flex min-h-dvh flex-col overflow-x-clip">
      <Top />
      <main className="flex flex-1 flex-col">
        <Keepable thing={thing} className="px-5 pt-4 pb-10 sm:px-8 sm:pt-8" size={110}>
          <div className="max-w-[1180px]">
            <To to={`/site/${page.site}`} className="say mb-6 flex w-fit items-center gap-3 rounded-full text-[17px]"><Face face={face} size={56} looks on={face.color} mood={voice.at !== null ? 'talk' : undefined} />{page.siteName || page.site}</To>
            <h1 className="shout text-[clamp(38px,6.4vw,92px)] text-balance [overflow-wrap:anywhere]">{page.title || page.site}</h1>
            <p className="say mt-7 flex flex-wrap gap-x-5 gap-y-1 text-[16px]">
              {page.published > 0 && <span>From {ago(page.published)}</span>}
              {page.words > 220 && <span>{Math.round(page.words / 220)} min to read</span>}
              <span>We were there {ago(page.fetched)}</span>
              {page.trackers > 0 && <span>{some(page.trackers, 'tracker')} left outside</span>}
            </p>
          </div>
        </Keepable>
        <div className="flex flex-wrap gap-2 px-5 pb-8 sm:px-8">
          <GlassButton size="lg" icon={<ArrowUpRight />} asChild><a href={page.url} rel="noreferrer noopener">Go to the page</a></GlassButton>
          {voice.able && page.blocks.length > 0 && <GlassButton size="lg" icon={voice.at !== null ? <Square /> : <Volume2 />} onClick={() => (sound.pop(), voice.turn())}>{voice.at !== null ? 'Enough' : 'Read it to me'}</GlassButton>}
          <GlassButton size="lg" onClick={() => keep(thing)}>Put a sticker on it</GlassButton>
          <GlassButton size="lg" onClick={() => back('/')}>Back</GlassButton>
        </div>
        <Sheet label="The page">
          <div className="mx-auto grid max-w-[1180px] gap-x-20 px-5 py-12 sm:px-8 sm:py-16 min-[1080px]:grid-cols-[minmax(0,1fr)_200px]">
            <article lang={page.lang || undefined} className="max-w-[720px]" style={{ fontSize: SIZES[size], lineHeight: 1.58, '--pen': `var(--${face.color})` } as CSSProperties}>
              {picture && <Photo src={pictureOf(picture, 1200)} alt={picture.alt} className="mb-10 max-h-[460px] w-full rounded-card" />}
              {page.noCopy && <p className="loud text-[1.4em]">Whoever made this page would rather have it read over there.</p>}
              {!page.noCopy && page.blocks.length === 0 && <p>{page.description || 'There are no words on this page, or none that we could find.'}</p>}
              {blocks.map((b, i) =>
                b.heading ? <h2 key={i} className="loud mt-[1.7em] mb-[.5em] text-[1.45em] text-balance">{b.text}</h2> : <p key={i} className="mb-[1em] rounded-lg [overflow-wrap:anywhere] transition-[background] duration-300" style={voice.at === page.blocks.indexOf(b) ? { background: `color-mix(in srgb, var(--${face.color}) 26%, transparent)`, boxShadow: `0 0 0 10px color-mix(in srgb, var(--${face.color}) 26%, transparent)` } : undefined}>{b.text}</p>,
              )}
              <p className="mt-16 text-[17px] text-quiet">This is how we saw it, {ago(page.fetched)}. What it says belongs to {page.site}.</p>
              <div className="mt-6 flex flex-wrap gap-2"><GlassButton size="lg" onClick={() => go(`/site/${page.site}`)}>More about {page.site}</GlassButton></div>
            </article>
            {side && (
              <aside className="sticky top-16 flex h-fit flex-col items-center gap-9 pt-6">
                <TurnDial value={size} onTurn={turn} label="Size of the words" valueText={`${SIZES[size]} points`} mark={3} size={132} clicks={18} />
                <p className="loud" style={{ fontSize: SIZES[size] * 1.5 }}>Words</p>
              </aside>
            )}
          </div>
        </Sheet>
      </main>
    </Room>
  )
}
