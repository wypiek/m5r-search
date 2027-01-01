import { type CSSProperties, useEffect, useRef } from 'react'
import { cn } from '../m5r'

export type Look = 'awake' | 'looking' | 'glee' | 'sad' | 'asleep'

/** The hyphen in the name. It does the looking. */
export function Eyes({ look = 'awake', className, style }: { look?: Look; className?: string; style?: CSSProperties }) {
  const box = useRef<SVGSVGElement>(null)
  const eyes = useRef<SVGGElement>(null)
  useEffect(() => {
    if (look === 'looking') return
    let frame = 0
    const turn = (x: number, y: number) => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(() => {
        const r = box.current?.getBoundingClientRect()
        if (!r || !eyes.current) return
        const [dx, dy] = [x - (r.left + r.width / 2), y - (r.top + r.height / 2)]
        const far = Math.hypot(dx, dy) || 1
        const reach = Math.min(1, far / Math.max(140, r.width))
        eyes.current.style.transform = `translate(${((dx / far) * reach * 26).toFixed(1)}px, ${((dy / far) * reach * 11).toFixed(1)}px)`
      })
    }
    const follow = (e: PointerEvent) => turn(e.clientX, e.clientY)
    // While somebody types it reads along.
    const read = (e: Event) => {
      if (!(e.target instanceof HTMLTextAreaElement)) return
      const r = e.target.getBoundingClientRect()
      const line = e.target.value.length % 24
      turn(r.left + (r.width * line) / 24, r.top + r.height / 2)
    }
    addEventListener('pointermove', follow, { passive: true })
    addEventListener('input', read)
    return () => (removeEventListener('pointermove', follow), removeEventListener('input', read), cancelAnimationFrame(frame))
  }, [look])
  const line = { fill: 'none', stroke: 'var(--eye, var(--room, var(--paper)))', strokeWidth: 11, strokeLinecap: 'round' } as const
  return (
    <svg ref={box} aria-hidden viewBox="0 0 190 100" className={cn('block overflow-visible', className)} style={style}>
      <rect width={190} height={100} rx={50} fill="currentColor" />
      <g ref={eyes} className={look === 'looking' ? 'eyes-looking' : undefined} style={{ transition: look === 'looking' ? undefined : 'transform .16s ease-out' }}>
        {look === 'glee' ? (
          <path {...line} d="M50 60q13 -22 26 0M114 60q13 -22 26 0" />
        ) : look === 'asleep' ? (
          <path {...line} d="M50 48q13 14 26 0M114 48q13 14 26 0" />
        ) : (
          <g className={look === 'looking' ? undefined : 'face-eyes'} style={{ transformOrigin: '95px 50px', fill: 'var(--eye, var(--room, var(--paper)))' }}>
            <rect x={51} y={24} width={24} height={52} rx={12} />
            <rect x={115} y={24} width={24} height={52} rx={12} />
            {look === 'sad' && <path d="M44 56L82 22V10H44ZM146 56L108 22V10H146Z" fill="currentColor" />}
          </g>
        )}
      </g>
    </svg>
  )
}

export function Logo({ size = 26, look }: { size?: number; look?: Look }) {
  return (
    <span role="img" aria-label="m5r-search" className="inline-flex items-center leading-none whitespace-pre select-none" style={{ fontSize: size, fontWeight: 1000, fontStretch: '128%', letterSpacing: '-0.05em', height: '0.9em' }}>
      <span aria-hidden>m5r</span>
      <Eyes look={look} style={{ height: '0.5em', margin: '0.12em 0.13em 0 0.15em' }} />
      <span aria-hidden>search</span>
    </span>
  )
}
