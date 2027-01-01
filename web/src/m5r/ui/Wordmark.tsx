import { type CSSProperties, useEffect, useRef } from 'react'
import { cn } from '../cn'

const Awake = ({ dot, glee }: { dot: boolean; glee: boolean }) => (
  <svg aria-hidden viewBox={dot ? '0 0 100 100' : '0 0 100 78'} className="overflow-visible" style={dot ? { height: '0.5em', width: '0.5em', margin: '0 0.02em 0 0.09em', alignSelf: 'flex-end' } : { height: '0.735em', width: '0.94em', margin: '0 0.035em 0 0.05em' }}>
    <rect width={100} height={dot ? 100 : 78} rx={dot ? 50 : 39} fill="currentColor" />
    <g transform={dot ? 'translate(0 11)' : undefined}>
      <g data-eyes style={{ transition: 'transform .16s ease-out', fill: 'var(--word-eye, var(--room, var(--paper)))', stroke: 'var(--word-eye, var(--room, var(--paper)))' }}>
        {glee ? (
          <path d="M24 44q9-13 18 0M58 44q9-13 18 0" style={{ fill: 'none' }} strokeWidth={7} strokeLinecap="round" />
        ) : (
          <g className="face-eyes" style={{ transformOrigin: '50px 39px' }} stroke="none">
            <rect x={25} y={20} width={17} height={38} rx={8.5} />
            <rect x={58} y={20} width={17} height={38} rx={8.5} />
          </g>
        )}
      </g>
    </g>
  </svg>
)

/** Your name, awake. Every o, 0 and full stop in it has eyes: they blink, and watch the pointer. */
export function Wordmark({ word, size = 30, glee = false, className, style }: { word: string; size?: number | string; glee?: boolean; className?: string; style?: CSSProperties }) {
  const box = useRef<HTMLSpanElement>(null)
  useEffect(() => {
    let frame = 0
    const look = (e: PointerEvent) => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(() => {
        for (const g of box.current?.querySelectorAll<SVGGElement>('[data-eyes]') ?? []) {
          const r = g.ownerSVGElement!.getBoundingClientRect()
          const dx = e.clientX - (r.left + r.width / 2)
          const dy = e.clientY - (r.top + r.height / 2)
          const far = Math.hypot(dx, dy) || 1
          const reach = Math.min(1, far / Math.max(120, r.width * 1.4))
          g.style.transform = `translate(${((dx / far) * reach * 13).toFixed(1)}px, ${((dy / far) * reach * 12).toFixed(1)}px)`
        }
      })
    }
    addEventListener('pointermove', look, { passive: true })
    return () => (removeEventListener('pointermove', look), cancelAnimationFrame(frame))
  }, [])
  return (
    <span ref={box} role="img" aria-label={word} className={cn('inline-flex items-center leading-none whitespace-pre select-none', className)} style={{ fontSize: size, fontWeight: 1000, fontStretch: '128%', letterSpacing: '-0.05em', height: '0.74em', ...style }}>
      {word.split(/([o0.])/i).filter(Boolean).map((part, i) => (/^[o0.]$/i.test(part) ? <Awake key={i} dot={part === '.'} glee={glee} /> : <span key={i} aria-hidden>{part}</span>))}
    </span>
  )
}
