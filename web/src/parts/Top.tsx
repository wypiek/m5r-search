import { Binoculars, Settings2, StickyNote } from 'lucide-react'
import type { ReactNode } from 'react'
import { GlassButton } from '../m5r/glass'
import { go, To, usePlace } from '../go'
import { useMedia } from '../m5r'
import { usePrefs } from '../prefs'
import { Logo, type Look } from './Logo'

const PLACES = [
  { to: '/stuck', name: 'Pages you put a sticker on', icon: <StickyNote /> },
  { to: '/crawl', name: 'Out there now', icon: <Binoculars /> },
  { to: '/settings', name: 'Settings', icon: <Settings2 /> },
]

/** The line at the top of every page. */
export function Top({ look, children }: { look?: Look; children?: ReactNode }) {
  const { path } = usePlace()
  const phone = useMedia('(max-width: 639px)')
  const small = useMedia('(max-width: 359px)')
  const kept = usePrefs().kept.length
  return (
    <header className="flex h-20 shrink-0 items-center gap-3 px-5 max-[359px]:gap-1 max-[359px]:px-4 sm:px-8">
      <To to="/" className="rounded-xl" aria-label="m5r-search, to the front page"><Logo look={look} size={small ? 15 : phone ? 19 : 26} /></To>
      <div className="min-w-0 flex-1">{children}</div>
      <nav className="flex gap-1.5 sm:gap-2">
        {PLACES.map((p) => (
          <span key={p.to} className="relative">
            <GlassButton size="lg" className="w-12 !px-0" aria-label={p.name} title={p.name} aria-current={path === p.to ? 'page' : undefined} onClick={() => go(path === p.to ? '/' : p.to)}>{p.icon}</GlassButton>
            {p.to === '/stuck' && kept > 0 && <span aria-hidden className="say pointer-events-none absolute -top-1 -right-1 grid h-5 min-w-5 place-items-center rounded-full bg-black px-1 text-[11px] text-white tabular-nums">{kept}</span>}
          </span>
        ))}
      </nav>
    </header>
  )
}
