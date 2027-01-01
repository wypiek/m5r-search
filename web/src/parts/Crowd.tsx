import { useMemo } from 'react'
import type { Stats } from '../api'
import { useGet } from '../api'
import { go } from '../go'
import { cn, Face, faceFor, type ToneName } from '../m5r'

/** The sites we know best, looking over the edge of the page. */
export function Crowd({ room, most, className }: { room: ToneName; most: number; className?: string }) {
  const { data } = useGet<Stats>('/api/stats')
  const all = useMemo(() => data?.biggest.slice(0, most) ?? [], [data, most])
  return (
    <div className={cn('flex items-end', className)}>
      {all.map((s, i) => (
        <button
          key={s.site}
          type="button"
          aria-label={`${s.site}, ${s.pages} pages`}
          onClick={() => go(`/site/${s.site}`)}
          className="group relative -ml-3 shrink-0 first:ml-0 focus-visible:outline-none"
          style={{ height: 52 }}
        >
          <span className="say pointer-events-none absolute bottom-[118px] left-1/2 z-10 -translate-x-1/2 translate-y-3 rounded-full bg-black px-3.5 py-1.5 text-[14px] whitespace-nowrap text-white opacity-0 transition-[opacity,transform] duration-200 ease-pop group-hover:translate-y-0 group-hover:opacity-100 group-focus-visible:translate-y-0 group-focus-visible:opacity-100">{s.site}</span>
          <span className="block transition-transform duration-300 ease-pop group-hover:-translate-y-12 group-focus-visible:-translate-y-12" style={{ transitionDelay: '0ms', marginTop: (i * 37) % 17 }}>
            <Face face={faceFor(s.site)} size={92} looks on={room} />
          </span>
        </button>
      ))}
    </div>
  )
}
